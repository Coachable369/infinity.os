"""Read track metadata from provider catalogs using application-supplied credentials."""
import html
import http.client
import json
import re
import ssl
from urllib.parse import urlencode

PAGE_SIZE = 10
MAX_RESPONSE = 512 * 1024


# ------------------------=
# FUNC: _request
# DESC: Sends credentials only to a fixed provider host and reads a bounded metadata response.
# ------------------=
def _request(host, method, target, headers, body):
    connection = http.client.HTTPSConnection(host, timeout=12, context=ssl.create_default_context())
    try:
        connection.request(method, target, body=body, headers=headers)
        response = connection.getresponse()
        if response.status != 200:
            raise OSError(f"{host} catalog returned HTTP {response.status}")
        raw = response.read(MAX_RESPONSE + 1)
        if len(raw) > MAX_RESPONSE:
            raise ValueError("Catalog response exceeds limit")
        return json.loads(raw)
    finally:
        connection.close()


# ------------------------=
# FUNC: search_tracks
# DESC: Returns track metadata and the continuation for this provider and query, using a supplied account grant.
# ------------------=
def search_tracks(provider, genre, credential, cursor=None, *, device_id=None, market=None, youtube_oauth=False, request=_request):
    genre = genre.strip()
    if not genre or len(genre) > 96 or not credential:
        raise ValueError("A genre and provider credential are required")
    if cursor is not None and (not isinstance(cursor, str) or not 1 <= len(cursor) <= 2048):
        raise ValueError("Invalid catalog cursor")
    headers = {"Accept": "application/json"}
    if provider == "YouTube":
        if youtube_oauth:
            headers["Authorization"] = "Bearer " + credential
        else:
            headers["X-Goog-Api-Key"] = credential
        params = dict(part="snippet", type="video", videoCategoryId="10", q=genre,
                      videoEmbeddable="true", videoSyndicated="true", maxResults=PAGE_SIZE)
        if cursor:
            params["pageToken"] = cursor
        data = request("www.googleapis.com", "GET", "/youtube/v3/search?" + urlencode(params), headers, None)
        tracks = [(row["id"]["videoId"], html.unescape(row["snippet"]["title"]), row["snippet"]["channelTitle"])
                  for row in data["items"] if row.get("id", {}).get("videoId")]
        return tracks, data.get("nextPageToken")
    headers["Authorization"] = "Bearer " + credential
    if provider == "Spotify":
        if cursor and not re.fullmatch(r"[0-9]{1,3}", cursor):
            raise ValueError("Invalid Spotify offset")
        offset = int(cursor or 0)
        if offset + PAGE_SIZE > 1000:
            raise ValueError("Spotify offset exceeds catalog limit")
        params = dict(type="track", q='genre:"' + genre.replace('"', '') + '"', limit=PAGE_SIZE, offset=offset)
        if market:
            params["market"] = market
        data = request("api.spotify.com", "GET", "/v1/search?" + urlencode(params), headers, None)["tracks"]
        tracks = [(row["id"], row["name"], ", ".join(a["name"] for a in row["artists"]))
                  for row in data["items"] if row and row.get("id") and row.get("is_playable", True)]
        step = offset + PAGE_SIZE
        return tracks, str(step) if data.get("next") and step + PAGE_SIZE <= 1000 else None
    if provider == "Amazon Music":
        if not device_id:
            raise ValueError("Amazon Music requires a registered device ID")
        headers.update({"X-Amzn-Device-Id": device_id, "Content-Type": "application/json"})
        params = {"first": PAGE_SIZE, "fields[track]": "id,title,artists", "fields[artist]": "name"}
        if cursor:
            params["after"] = cursor
        if market:
            params["territory"] = market
        body = json.dumps({"searchFilters": [{"query": genre}]}).encode()
        data = request("api.music.amazon.com", "POST", "/v2/search/tracks?" + urlencode(params), headers, body)
        tracks = [(row["id"], row["title"], ", ".join(a["name"] for a in row.get("artists", [])))
                  for row in data["items"] if row.get("id")]
        return tracks, data.get("nextToken")
    raise ValueError("Unsupported music catalog")


class _DesktopAuthorization:
    """One pending authorization for a registered InfinityOS application callback."""

    # ------------------------=
    # FUNC: __init__
    # DESC: Binds the consent attempt to a public application ID, callback, nonce and PKCE verifier.
    # ------------------=
    def __init__(self, client_id, redirect_uri):
        import secrets
        import time
        from urllib.parse import urlsplit
        callback = urlsplit(redirect_uri)
        if (not client_id or callback.query or callback.fragment or callback.username or callback.password
                or not callback.hostname or not (callback.scheme == "https" or
                    (callback.scheme == "http" and callback.hostname in ("127.0.0.1", "::1")))):
            raise ValueError("Invalid registered callback")
        self.client_id = client_id
        self.redirect_uri = redirect_uri
        self.state = secrets.token_urlsafe(32)
        self.verifier = secrets.token_urlsafe(48)
        self.deadline = time.monotonic() + 600

    # ------------------------=
    # FUNC: consent_url
    # DESC: Builds the provider consent URL with the challenge and catalog scope.
    # ------------------=
    def consent_url(self):
        import base64
        import hashlib
        challenge = base64.urlsafe_b64encode(hashlib.sha256(self.verifier.encode("ascii")).digest()).rstrip(b"=")
        return self.authorize_endpoint + "?" + urlencode({**self.consent_parameters,
            "response_type": "code", "client_id": self.client_id, "redirect_uri": self.redirect_uri,
            "state": self.state, "code_challenge_method": "S256", "code_challenge": challenge})

    # ------------------------=
    # FUNC: complete
    # DESC: Validates the exact callback and exchanges a matching authorization code once.
    # ------------------=
    def complete(self, callback_uri, request=_request):
        import secrets
        import time
        from urllib.parse import parse_qs, urlsplit
        callback = urlsplit(callback_uri)
        params = parse_qs(callback.query, keep_blank_values=True, max_num_fields=12)
        states = params.get("state", [])
        if (not self.verifier or time.monotonic() >= self.deadline or callback.fragment
                or callback._replace(query="").geturl() != self.redirect_uri or len(states) != 1
                or not states[0].isascii() or not secrets.compare_digest(states[0], self.state)):
            raise ValueError("Invalid or expired sign-in")
        verifier, self.verifier = self.verifier, None
        codes = params.get("code", [])
        if "error" in params or len(codes) != 1 or not codes[0]:
            raise ValueError("Sign-in was not authorized")
        payload = urlencode({**self.token_parameters, "grant_type": "authorization_code", "client_id": self.client_id,
                             "redirect_uri": self.redirect_uri, "code_verifier": verifier, "code": codes[0]})
        response = request(self.token_host, "POST", self.token_path,
                           {"Content-Type": "application/x-www-form-urlencoded"}, payload.encode("ascii"))
        if str(response.get("token_type", "")).lower() != "bearer" or not response.get("access_token"):
            raise ValueError("Provider did not return a bearer token")
        return response


class SpotifyAuthorization(_DesktopAuthorization):
    authorize_endpoint = "https://accounts.spotify.com/authorize"
    token_host = "accounts.spotify.com"
    token_path = "/api/token"
    consent_parameters = {}
    token_parameters = {}


class YouTubeAuthorization(_DesktopAuthorization):
    authorize_endpoint = "https://accounts.google.com/o/oauth2/v2/auth"
    token_host = "oauth2.googleapis.com"
    token_path = "/token"
    consent_parameters = {"scope": "https://www.googleapis.com/auth/youtube.readonly"}

    # ------------------------=
    # FUNC: __init__
    # DESC: Uses the desktop client's loopback callback and keeps its token parameters out of the consent URL.
    # ------------------=
    def __init__(self, client_id, redirect_uri, client_secret=None):
        from urllib.parse import urlsplit
        super().__init__(client_id, redirect_uri)
        callback = urlsplit(redirect_uri)
        if callback.scheme != "http" or callback.hostname not in ("127.0.0.1", "::1") or not callback.port:
            raise ValueError("A loopback listener with an explicit port is required")
        self.token_parameters = {"client_secret": client_secret} if client_secret else {}
