Dipole shows a compact battery icon with charge-proportional fill. A small percentage appears to its left when the status bar has room; other status marks take priority. A nonzero charge retains a visible sliver; only 100% fills the icon completely. Warning colours and the cut-off blink still apply.

The percentage is estimated from calibrated voltage and a discharge curve, smoothed over time and held during TX/recovery. It is **not a count of remaining mAh**. Battery ageing, temperature and load affect the estimate.

See Status at **MENU 0 0** for the numeric estimate.

![Battery status](../../images/battery-indicator.png)

The percentage changes gradually to avoid jumping with short voltage variations. At power-on,
the small percentage field shows **--** until the reading settles. Low-voltage warnings remain active;
Low Power Mode's automatic entry waits for the settled reading. The compact icon and outside percentage
keep their usual positions.
