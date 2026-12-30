"""Exercise metadata paging and track selection with deterministic provider responses."""
import json
import sys
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

sys.path.append(str(Path(__file__).resolve().parents[1] / "sdk/python"))
from infinity_music_catalog import search_tracks


# ------------------------=
# FUNC: request
# DESC: Validates each outgoing page request and returns different recording IDs across pages.
# ------------------=
def request(host, method, target, headers, body):
    query = parse_qs(urlsplit(target).query)
    if host == "www.googleapis.com":
        assert method == "GET" and headers["X-Goog-Api-Key"] == "test" and query["q"] == ["jazz"]
        page = query.get("pageToken", ["one"])[0]
        data = {"items": [{"id": {"videoId": page}, "snippet": {"title": "A &amp; B", "channelTitle": "C"}}]}
        if page == "one":
            data["nextPageToken"] = "two"
        return data
    assert headers["Authorization"] == "Bearer test"
    if host == "api.spotify.com":
        assert method == "GET" and query["q"] == ['genre:"jazz"']
        offset = query["offset"][0]
        return {"tracks": {"items": [{"id": offset, "name": "Track", "artists": [{"name": "Artist"}]},
                                      {"id": "restricted", "is_playable": False}],
                           "next": "next" if offset == "0" else None}}
    assert host == "api.music.amazon.com" and method == "POST" and headers["X-Amzn-Device-Id"] == "device"
    assert json.loads(body)["searchFilters"] == [{"query": "jazz"}]
    token = query.get("after", ["one"])[0]
    return {"items": [{"id": token, "title": "Track", "artists": [{"name": "Artist"}]}],
            "nextToken": "two" if token == "one" else None}


for provider in ("YouTube", "Spotify", "Amazon Music"):
    tracks, cursor = search_tracks(provider, "jazz", "test", device_id="device", request=request)
    more, end = search_tracks(provider, "jazz", "test", cursor, device_id="device", request=request)
    assert len(tracks) == len(more) == 1 and tracks[0][0] != more[0][0] and end is None
    if provider == "YouTube":
        assert tracks[0][1] == "A & B"

from infinity_music_catalog import SpotifyAuthorization
from urllib.parse import urlencode
import base64
import hashlib

redirect = "http://127.0.0.1:8976/music"
attempt = SpotifyAuthorization("app", redirect)
consent = parse_qs(urlsplit(attempt.consent_url()).query)
callback = redirect + "?" + urlencode({"code": "code", "state": consent["state"][0]})


# ------------------------=
# FUNC: exchange
# DESC: Checks that the token exchange proves possession of the original verifier.
# ------------------=
def exchange(host, method, target, headers, body):
    assert (host, method, target) == ("accounts.spotify.com", "POST", "/api/token")
    fields = parse_qs(body.decode())
    assert fields["redirect_uri"] == [redirect] and fields["code"] == ["code"]
    digest = hashlib.sha256(fields["code_verifier"][0].encode()).digest()
    assert base64.urlsafe_b64encode(digest).decode().rstrip("=") == consent["code_challenge"][0]
    return {"token_type": "Bearer", "access_token": "fixture"}


for invalid in (callback.replace("127.0.0.1", "elsewhere.test"), callback + "&state=duplicate"):
    try:
        attempt.complete(invalid, exchange)
    except ValueError:
        pass
    else:
        raise AssertionError("An unrelated callback was accepted")
assert attempt.complete(callback, exchange)["access_token"] == "fixture"
try:
    attempt.complete(callback, exchange)
except ValueError:
    pass
else:
    raise AssertionError("Consumed authorization was reused")

from infinity_music_catalog import YouTubeAuthorization

google = YouTubeAuthorization("desktop-id", redirect, "fixture-secret")
consent_url = urlsplit(google.consent_url())
consent = parse_qs(consent_url.query)
assert consent_url.hostname == "accounts.google.com"
assert consent["scope"] == ["https://www.googleapis.com/auth/youtube.readonly"]
assert "client_secret" not in consent


# ------------------------=
# FUNC: google_exchange
# DESC: Checks the registered Google token destination, callback and PKCE binding.
# ------------------=
def google_exchange(host, method, target, headers, body):
    assert (host, method, target) == ("oauth2.googleapis.com", "POST", "/token")
    fields = parse_qs(body.decode())
    assert fields["client_id"] == ["desktop-id"] and fields["client_secret"] == ["fixture-secret"]
    assert fields["redirect_uri"] == [redirect] and fields["code"] == ["fixture-code"]
    digest = hashlib.sha256(fields["code_verifier"][0].encode()).digest()
    assert consent["code_challenge"] == [base64.urlsafe_b64encode(digest).decode().rstrip("=")]
    return {"token_type": "Bearer", "access_token": "google-fixture"}


callback = redirect + "?" + urlencode({"state": google.state, "code": "fixture-code"})
assert google.complete(callback, google_exchange)["access_token"] == "google-fixture"
for invalid in ("https://example.com/music", "http://127.0.0.1/music"):
    try:
        YouTubeAuthorization("desktop-id", invalid)
    except ValueError:
        pass
    else:
        raise AssertionError("Non-listener Google redirect accepted")
