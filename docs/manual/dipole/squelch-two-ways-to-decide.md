The **Chip, Calibrated and Adaptive** methods are selected at **MENU 0 9 5**. This controls ordinary receive and scanning; the APRS path and HF receiver keep their own detectors.

Adaptive keeps up to 32 quiet references in RAM, separately by MHz, demodulation/bandwidth and receiver. Quiet observations accumulate across visits; gaps do not count as learning or opening confirmation. A quiet neighbour in the same MHz can train a busy frequency. Monitor, SQL 0, a candidate or admitted audio freezes learning.

Before enough quiet time has been observed, the reference is provisional and factory-derived. A progress percentage measures valid observation time; it is not a speech detector. Learned floors are lost on power off or **Reset noise floors**; the settings themselves are saved.

| Control | Effect |
| --- | --- |
| Floor margin | Required RSSI above the learned reference. |
| SQL step | Extra margin per SQL level, adjustable from 0 to 6 dB. |
| RSSI hysteresis | Different opening and closing RSSI requirements. |
| Noise open / close / ceiling | Quality gates; lower noise readings are cleaner. The ceiling can close audio despite a minimum-open hold. |
| Timing | Retune settling, opening/closing confirmation and optional minimum-open time. |
| Learning | Quiet-noise gate, accumulated learning time, reset and live reference. |

A failed RSSI **or** noise condition can close the software detector. Continuous interference can still resemble a carrier. Adjust against both unwanted noise and real transmissions; a quiet radio alone does not establish sensitivity.

![Learned reference](../../images/sql-noise-base.png)
