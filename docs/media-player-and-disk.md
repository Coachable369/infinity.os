# Media Player

Open **Media Player** in the launcher and choose a personal file in Library, or double-click that file in File Navigator to start playback. Space pauses or resumes. The position slider seeks, Previous and Next move through your library, and Volume controls the player's output.

The player decodes MP3, PCM WAV, and FLAC audio. MP4, M4A, and MOV containers support AAC, ALAC, MP3, H.264, MPEG-4 Part 2, and MJPEG streams. Each media object may contain up to 4 MiB, the current Object Store download limit. The library includes your personal media and shared Documents media readable by your account. Video is scaled proportionally to fit 512 × 288. Output is local to the guest.

The native Python process owns the decoder, file snapshot, and UI. The kernel checks the signed-in session and the immutable player entry point before granting file access or speaker output. The build compiles a decoder-only subset of [FFmpeg 7.1.3](https://ffmpeg.org/releases/ffmpeg-7.1.3.tar.xz). The exact configuration and checksum are in `tools/native-python/media_build.py`. The linked decoder libraries, individual Python object files, and link command are reproducible with `./build-kit run make builds/toolchains/aarch64/python.elf` or the equivalent x86_64 target. The packaged Python license file includes the FFmpeg license.

# Disk

Type `disk` in the local Command Window. The first view shows the mounted system disk, its GPT partitions, and proportional colored bars. Select a partition with the arrows and press Enter. The Infinity container shows space used and personal files ranked by size. FAT16/32 partitions provide a bounded read-only short-name listing. Other partition types show their size and starting sector.

Enter on a file shows the full name and exact byte size. **D**, then **Y**, moves the selected owned file to Trash. **U** restores a Trash entry. Pressing **D**, then **Y**, on a Trash entry deletes it and collects unreferenced storage blocks. **R** refreshes, **Left** returns to the previous view, and **Q** returns to the terminal.

## Bundled examples

`/System/Infinity-Chime.wav`, `/System/Infinity-Melody.mp3`, and
`/System/Infinity-Motion.mp4` are original six-second examples, included in both
live and installed system catalogs. Open Media Player using the existing Media
icon, then Library; or navigate File Navigator to `/System` and double-click any
example to play it. The MP4 contains H.264 video and AAC audio. Samples are
read-only shared resources; personal media permissions are unchanged.

Regenerate examples with `./build-kit run python3 tools/build-media-samples.py`.
The arpeggio is synthesized locally and the video reuses the packaged Media
artwork. No downloaded music or videos are required.

The disk overview positions partitions by their actual LBA extents. Its separate
pool bar measures allocated object-store blocks, not partition reservations or
file logical sizes. Non-pool filesystem usage is not inferred. In short windows
the diagram collapses so partition navigation remains available.

### Compact player and streaming links

Choose **Mini player** to keep the current track and controls on the desktop. **Expand**, Escape or closing the compact view restores the library. The decoder, playback position and volume belong to the same player throughout.

Paste a YouTube, Spotify or US Amazon Music share link into **Search**, then press Enter. Enter a genre and press Enter to see matching library filenames and separate search actions for YouTube, Spotify, and Amazon Music. Open a provider row to search its website. Library results are paged in groups of 25. These actions open the official provider site in Infinity Browser. The browser currently links a dummy media backend, so successful navigation does not establish streaming audio or video playback.

## Register the online music providers

**YouTube.** In Google Cloud, create a project named InfinityOS Media Player. Enable YouTube Data API v3. Under Google Auth Platform, complete Branding, choose External and Testing under Audience, and add the Google account that will test the app. In Data Access add `https://www.googleapis.com/auth/youtube.readonly`. Under Clients create a Desktop app OAuth client. Save the downloaded JSON privately outside the repository and ISO. Provide the public client ID and the location of the private configuration to the developer. The desktop flow needs a browser and loopback listener inside the same guest. The embedded video player separately needs a visible supported web surface, a valid client identity and working media output. [Cloud console](https://console.cloud.google.com/) · [Desktop authorization](https://developers.google.com/identity/protocols/oauth2/native-app) · [YouTube player](https://developers.google.com/youtube/iframe_api_reference)

**Spotify.** Contact Spotify for a partner integration decision first. Describe the ARM desktop, simultaneous YouTube, Spotify and Amazon Music catalog groups, in-app playback, and whether voice or AI can control the service. Request written permission and the supported playback SDK for this design. Standard Developer Policy sections III.3 and III.5 restrict voice assistants and combining Spotify with other services. If authorized, register the application using Spotify's assigned program, register the exact callback (the current test contract uses `http://127.0.0.1:8976/music`), and arrange a Premium test listener with access to the application. Provide the public client ID and SDK requirements. [Partner program](https://developer.spotify.com/partner) · [Policy](https://developer.spotify.com/policy) · [Dashboard](https://developer.spotify.com/dashboard)

**Amazon Music.** Contact an Amazon Music Business Development representative and request admission to the Amazon Music Web API v2 closed beta for an ARM desktop player. Describe the combined catalog and request catalog search, full-track playback, supported territories, DRM provisioning and a test account. Ask Amazon to enable the approved Login with Amazon security profile for `music::catalog` and `music::playback` and confirm its callback and device registration requirements. Provide the assigned public client ID, approved device and playback requirements, and test territory. Keep credentials and license material outside the repository and ISO. [Music Web API access](https://developer.amazon.com/docs/music/API_web_overview_v2.html) · [Login with Amazon for Music](https://developer.amazon.com/docs/music/API_web_LWA.html)
