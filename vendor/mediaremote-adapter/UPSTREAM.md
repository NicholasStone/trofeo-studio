# MediaRemote Adapter

Source: https://github.com/ungive/mediaremote-adapter
Pinned commit: 9e9dcbe4f05e322a35e818c256b3e960c3a74f28
License: BSD-3-Clause (see LICENSE).

Trofeo compiles the upstream adapter sources as an ad-hoc signed dynamic library
inside Cargo OUT_DIR and embeds it with the upstream Perl loader. Runtime uses
only `stream --no-diff --micros --debounce=100` to observe the system
Now Playing session; no playback-control commands are exposed or invoked.
The stream runs in a separate helper process and stops when unused. This
compatibility adapter uses Apple's private MediaRemote framework.
Artwork is bounded, resized to at most 256 px and cached before reaching Lua.
