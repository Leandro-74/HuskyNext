# Keyboard State Read Research

Feasibility research tracked in issue #14: can HuskyNext read the keyboard's
current lighting state (effect, brightness, speed, color), instead of only
writing it? The physical buttons on the keyboard change that state without
the program knowing, so the saved configuration can silently diverge from
the real device state.

Status: **not investigated yet** — the hardware session is pending (the
keyboard is attached to the user's other notebook).

## What is known today

- The lighting interface is documented as write-only (see
  [PROTOCOL.md](PROTOCOL.md)): host-to-device `SET_REPORT` (Report ID
  `0x04`, 64 bytes), and the keyboard never replies on that interface.
- The application only ever writes (`hidapi` `write`); there is no read
  call anywhere in `src/`.
- That conclusion comes from reverse engineering the official software's
  **output** traffic. No read path has been tested on any interface: not
  feature reports, not other HID collections, not unsolicited input
  reports after pressing the physical lighting buttons.

## Hypotheses to test

1. **Feature reports**: some interface (probably a vendor-specific one)
   answers `GET_FEATURE_REPORT` with the current lighting state.
2. **Unsolicited input reports**: pressing the physical effect/color
   buttons emits input reports on some collection that encode the new
   state.
3. **Official software reads**: the vendor application polls or reads
   state before writing (visible as read transfers in a USB capture).

## Investigation protocol

Run with the real keyboard attached. Linux is preferred (direct `hidraw`
access); the notebook with Arch Linux is the intended machine.

1. **Inventory the device's interfaces** — record every HID interface of
   the Sonix `0C45:8501`, not just the lighting candidate:
   - `lsusb -v -d 0c45:8501` (interfaces, drivers, endpoints);
   - `/sys/class/hidraw/*/device/report_descriptor` and the matching
     `uevent` (usage page/usage per node);
   - `huskynext --list` output.
2. **Passive listening** — open each of the device's `hidraw` nodes and
   read with a short timeout while, in separate labeled phases:
   (a) pressing the physical lighting buttons to change effect/color,
   (b) changing effects in the official software (if available),
   (c) running `huskynext --test`. Log interface, Report ID, and payload
   hex of anything received. (A throwaway reader built on the `hidapi`
   crate's `read_timeout`, or a small Python `hid` script, is enough.)
3. **Feature reports** — for each vendor-specific interface, request
   `GET_FEATURE_REPORT` for Report IDs `0x00`–`0x07` (via the `hidapi`
   crate's feature-report API or the `HIDIOCGFEATURE` ioctl) before and
   after changing effect, brightness, speed, and color through both the
   physical buttons and `huskynext --test`. Diff the responses.
4. **USB capture** — with `usbmon` (root) or Wireshark, capture traffic
   while the official software changes effects; look for read transfers
   (`GET_REPORT`, interrupt IN) on the lighting interface or any other
   interface of the device.

## Decision criteria

Readable state exists only if at least one of these holds:

- a feature-report payload changes deterministically when effect,
  brightness, speed, or color changes (and maps back to the fields in
  `KeyboardState`); or
- unsolicited input reports correlate with physical changes and encode
  the state fields.

A fixed echo, version string, or unrelated payload does not count.
If nothing responds on any interface, the conclusion is that the firmware
does not expose the state, and the write-only limitation in
[PROTOCOL.md](PROTOCOL.md) stands as tested fact.

## Results

Pending. Record here, with date and machine/OS: interface inventory,
commands used, raw hex excerpts grouped by phase, and the conclusion.
Attach nothing sensitive (no device serials beyond the public IDs
already documented).

## If reading turns out to be possible (design sketch)

- A diagnostic `huskynext --read` command that prints the parsed state.
- An on-demand "Read from keyboard" action in the GUI — never continuous
  polling: holding the vendor interface open in the background can
  conflict with normal use, especially on Windows where HID handles may
  be exclusive.
- The inverse of `KeyboardState::report()` to decode the payload.
- Open decision: synchronize only on explicit user action (recommended),
  rather than overwriting the saved configuration on every startup.
