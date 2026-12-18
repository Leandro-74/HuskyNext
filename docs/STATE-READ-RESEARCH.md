# Keyboard State Read Research

Feasibility research tracked in issue #14: can HuskyNext read the keyboard's
current lighting state (effect, brightness, speed, color), instead of only
writing it? The physical buttons on the keyboard change that state without
the program knowing, so the saved configuration can silently diverge from
the real device state.

Status: **partially investigated** — software-side probes ran on
2026-12-16 with the real keyboard on Arch Linux (see Results). The
physical-button phase is still pending; it will run when the user is
at the keyboard again.

## What is known today

- The lighting interface is documented as write-only (see
  [PROTOCOL.md](PROTOCOL.md)): host-to-device `SET_REPORT` (Report ID
  `0x04`, 64 bytes). It was believed to never reply — incorrect: the
  device does send an input report back on the same interface (see
  Results), but that payload mirrors the host's last output report
  instead of reporting device state.
- The application only ever writes to the HID device (`hidapi`
  `write`); there is no HID read call anywhere in `src/`.
- That conclusion originally came from reverse engineering the official
  software's **output** traffic. The software-side read paths have now
  been tested (see Results): feature reports return no data, control
  `GET_REPORT` for input reports is stalled by the device, and the
  lighting interface's input report mirrors the last output report.
- Unsolicited input reports after pressing the physical lighting
  buttons have not been tested yet; that phase is pending.

## Hypotheses to test

1. **Feature reports**: some interface (probably a vendor-specific one)
   answers `GET_FEATURE_REPORT` with the current lighting state.
   Tested negative on Linux (see Results).
2. **Unsolicited input reports**: pressing the physical effect/color
   buttons emits input reports on some collection that encode the new
   state. After output reports the device does emit input reports, but
   they mirror the sent packet; after physical button presses this is
   still untested.
3. **Official software reads**: the vendor application polls or reads
   state before writing (visible as read transfers in a USB capture).
   Not tested.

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

### 2026-12-16 — Arch Linux (kernel 7.3.6-arch1-1), real keyboard

Device attached as Sonix `0C45:8501` (`bcdDevice` 0x0109). Commands:
`lsusb -v`, sysfs `report_descriptor` parsing, `huskynext --list`, and
a throwaway Python probe (hidapi plus raw hidraw ioctls and passive raw
reads on both hidraw nodes). No product code changed; the saved
lighting state was restored after each phase.

**Interface inventory**

- Interface 0 (interrupt IN endpoint, 8 bytes): boot keyboard. Its
  79-byte descriptor declares ordinary keyboard input/output plus the
  device's only feature report: 64 bytes under Consumer usage page
  `0x0C`, usage `0x00`, without a Report ID.
- Interface 1 (interrupt IN endpoint, 64 bytes): 194-byte descriptor
  with five collections — keyboard (Report ID `0x01`), System
  (`0x02`), Consumer (`0x03`, one 16-bit field), vendor
  `0xFF1C`/usage `0x0092` (`0x04`: **Output 63 bytes and Input
  63 bytes**), and mouse (`0x05`). No feature reports on this
  interface.

**Feature reports — negative**

- `hidraw1` (interface 1): `GET_FEATURE_REPORT` for IDs `0x00`–`0x07`
  failed with `EPIPE`, via hidapi and raw `HIDIOCGFEATURE` alike.
- `hidraw0` (interface 0): `HIDIOCGFEATURE` for the declared 64-byte
  feature returned success with 0 bytes and an untouched buffer — at
  baseline, after `HIDIOCSFEATURE` (which ACKs, returning 64), and
  after changing the lighting through the output report. The device
  ACKs feature writes but never returns feature data here.

**Input reports after output reports — mirror, not state**

- Idle baseline: no spontaneous reports on either node.
- Every lighting output report (via `huskynext --test` and direct
  hidapi writes) was followed within about 1 ms by an interrupt-IN
  input report ID `0x04`, 64 bytes, on interface 1 — byte-identical to
  the packet sent in all valid-header cases.
- Mirror proof: a packet with a normal header but effect, brightness,
  speed, and RGB all `0xEE` echoed back with the `0xEE` fields
  unchanged. The reply copies the host's last output buffer; it does
  not substitute current or sanitized device state. Changing header
  byte 1 (`0xA1` to `0xA2`) or byte 2 (`0x01` to `0x02`) also echoed
  verbatim, so those bytes do not turn the reply into a state query.
  Which of the remaining header bytes the firmware validates was not
  isolated.
- Zero packet (`0x04` plus 63 zero bytes, sent twice): the reply was
  `04 00 00 00 00 00 00 FF 00 …` both times, with no state fields
  filled in. A normal packet carries `0x55` at offset 7; the exact
  validity semantics are unknown.
- Control reads of input reports are stalled: `HIDIOCGINPUT` and
  hidapi `get_input_report(4, …)` returned `EPIPE`, and
  `HIDIOCSINPUT` with a zero packet also returned `EPIPE` with no
  interrupt-IN reply. Input ID `0x04` arrives only unsolicited,
  immediately after an output report.
- Companion report: most valid-header writes were followed about
  1 ms later by a Consumer input report `03 01 04` (constant payload
  `0x01 0x04`). It was present on every write in the software phases
  that changed the effect byte from the previous packet sent
  (including the invalid `0xEE` packet), absent after the zero
  packet, and absent on rewrites that kept the effect byte
  unchanged. Working hypothesis: the firmware emits this constant
  report when the effect code changes. It carried no state fields in
  the phases observed.

Hex excerpts (software phases):

```text
sent (Rainbow):       04 a1 01 06 38 00 00 55 00 0d 02 00 00 00 ff 57 33 00 …
reply (same packet):  04 a1 01 06 38 00 00 55 00 0d 02 00 00 00 ff 57 33 00 …
sent (0xEE fields):   04 a1 01 06 38 00 00 55 00 ee ee ee 00 00 ee ee ee 00 …
reply (same packet):  04 a1 01 06 38 00 00 55 00 ee ee ee 00 00 ee ee ee 00 …
sent (zero packet):   04 00 00 00 00 00 00 00 …
reply:                04 00 00 00 00 00 00 ff 00 …
companion (most writes): 03 01 04
```

**Not tested yet**

- Passive listening while pressing the physical lighting buttons
  (do spontaneous reports encode the state?) — pending; the user was
  away from the keyboard for this phase.
- Post-physical-change solicitation probes (zero packet, `0xEE`
  packet, feature reads) — depend on the physical phase.
- USB capture (`usbmon`, root) while the official software changes
  effects — not attempted: no official software on this machine, and
  usbmon was not accessible without root.
- Visual confirmation that header-variant packets change the
  lighting — not recorded; the echo evidence above does not depend
  on it.

**Interim conclusion**

Feature reads and control input reads are tested negatives on Linux.
The solicited input reply to a lighting write mirrors the host's own
packet (proven with `0xEE` fields), so it cannot reveal changes made
via the physical buttons. Whether physical changes emit spontaneous
reports encoding the state is the one hypothesis still open. Per the
decision criteria, issue #14 stays open until that phase runs; if it
finds nothing, the tested write-only limitation replaces the current
wording in [PROTOCOL.md](PROTOCOL.md) (noting the mirror echo) and
the issue closes.

## If reading turns out to be possible (design sketch)

- A diagnostic `huskynext --read` command that prints the parsed state.
- An on-demand "Read from keyboard" action in the GUI — never continuous
  polling: holding the vendor interface open in the background can
  conflict with normal use, especially on Windows where HID handles may
  be exclusive.
- The inverse of `KeyboardState::report()` to decode the payload.
- Open decision: synchronize only on explicit user action (recommended),
  rather than overwriting the saved configuration on every startup.
