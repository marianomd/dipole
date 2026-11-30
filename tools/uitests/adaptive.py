"""Unified squelch selection and conditional adaptive controls."""
from .core import test

@test("MENU-3", "MENU-5", "MENU-14", "MENU-16", pages=("Group", "Info"))
def learned_noise_controls(t):
    u=t.keys("MENU 0 1")
    t.eq(len(u.rows),6,"Scan contains scan controls only")
    t.home();u=t.keys("MENU 0 9 5")
    t.eq(u.names(),["Method","Floor margin","Level step","RSSI hyst","Noise open","Noise close","Noise ceiling","Timing","Learning"],"one Squelch menu")
    original=u.sel["value"]
    for _ in range(3):
        if u.sel["value"]=="Chip":break
        u=t.keys("RIGHT")
    t.eq(u.sel["value"],"Chip","unified method includes Chip")
    t.check(all(r.get("grey") for r in u.rows[1:]),"adaptive controls disabled on Chip",u.rows)
    u=t.keys("RIGHT")
    t.eq(u.sel["value"],"Calibrated","calibrated software method")
    t.check(all(r.get("grey") for r in u.rows[1:]),"adaptive controls disabled on Calibrated",u.rows)
    u=t.keys("RIGHT")
    t.eq(u.sel["value"],"Adaptive","adaptive software method")
    t.check(not any(r.get("grey") for r in u.rows),"adaptive controls enabled",u.rows)
    u=t.keys("8")
    t.eq(u.names(),["Settle time","Open confirm","Close confirm","Minimum open"],"Timing section")
    t.eq(u["help"]["args"][0],"MENU 0 9 5 8 1","canonical path through Squelch")
    u=t.keys("BACK 9")
    t.eq(u.names(),["Learn noise","Learn time","Reset noise floors","Noise floor live"],"Learning section")
    u=t.keys("4")
    t.eq(u.title,"SQL floor","live reference")
    t.keys("BACK BACK 1")
    for _ in range(3):
        if t.ui().sel["value"]==original:break
        t.keys("RIGHT")
