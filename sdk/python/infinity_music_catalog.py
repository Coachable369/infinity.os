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
def search_tracks(provider, genre, credential, cursor=None, *, device_id=None, market=None, request=_request):
    genre = genre.strip()
    if not genre or len(genre) > 96 or not credential:
        raise ValueError("A genre and provider credential are required")
    if cursor is not None and (not isinstance(cursor, str) or not 1 <= len(cursor) <= 2048):
        raise ValueError("Invalid catalog cursor")
    headers = {"Accept": "application/json"}
    if provider == "YouTube":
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
