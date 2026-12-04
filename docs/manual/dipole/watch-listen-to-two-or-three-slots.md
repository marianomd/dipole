Open **MENU 0 1 1 — Watch** (also **MENU 7** in Quick settings).

| Mode | What is checked |
| --- | --- |
| Off | Ordinary receive on the selected slot. |
| A+B | The first two slots. |
| A+B+C | All three slots. |
| A+B+C+Zone | The slots plus eligible memories in the active channel slot's zone. |
| Zone only | Eligible memories in the active channel slot's zone, one visit each per pass. |

Factory **LP 4 toggles off/on**, restoring the last enabled mode. To cycle all five choices, assign **MENU 0 1 1** to a numeric long press in Shortcuts.

### What stays on screen

Background zone checks leave the selected reference channel visible. A confirmed hit brings the received memory onto that card. The default **Return** restores the original reference afterward. **Development after 1.0.3:** choose **MENU 0 1 6 9 — Zone after RX → Stay** to keep the heard memory selected after the ordinary two-second reply window. Zone Watch continues; the next received memory can become the new selection. Both choices keep the same active slot and selected zone, including Local. Zone memories receive equal turns: the reference counts once if it belongs to the zone, with no extra priority revisit.

**ZW** indicates zone search; **ZP** indicates its zone portion is paused. The status bar reports frequency checks per second (**f/s**), which is a measured revisit rate, not a promise to detect every brief call. Channel headers show total zone membership in parentheses, including members excluded from scanning.

### Hits, reply and skips

- **BACK on Home opens Watch hits**; BACK from that list returns Home while Watch continues.
- **Hold BACK on Home**, factory LP 4, or SIDE 2 in Watch hits stops Watch.
- A confirmed hit is logged. Its history bars show received strength rather than just activity/no activity.
- On a held zone hit, **PTT A** uses that exact memory and its normal TX restrictions. After key-up/refusal, Return restores the original reference and Stay keeps the heard memory. Between hits PTT uses the reference.
- After a hit ends there is the ordinary two-second resume wait. The zone's dedicated-Scan **Stop on hit** setting does not disable continuous Zone Watch.
- An LP assigned to **Skip toggle, MENU 0 1 6 7**, excludes/restores the displayed memory, including the exact held hit. **SKIP** is shown in red.

### VFO, other tasks and battery

In **VFO mode**, the active slot has no zone to scan: Zone only listens to the displayed frequency; combined mode retains its ordinary slot checks. Use **SIDE 2 dedicated Scan** to sweep a VFO range. Returning to a channel resumes the stored zone.

APRS, active KISS, Tracker and Pager ownership suspend the extra zone; the selected Watch setting is retained. HF and exclusive RF tools, monitor, Low Power Mode and dedicated Scan also suspend it. The Single + scope strip does not sweep while Zone Watch uses its RF path. Both Beken chips have band-specific paths; they are not interchangeable receivers for simultaneous independent sweeps.

A running zone scan keeps the receiver awake, so **Battery Save does not reduce its f/s**. More memories increase the time between visits; skipped, APRS and HF-path memories are not candidates.

![Zone after RX: Stay](../../images/zone-after-rx.png)

![Zone Watch](../../images/zone-watch.png)
![Watch hits](../../images/watch-hits.png)
