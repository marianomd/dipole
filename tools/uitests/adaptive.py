"""Learned-noise policy controls and live reference page."""
from .core import test


@test("MENU-3", "MENU-5", "MENU-16", pages=("Group", "Info"))
def learned_noise_controls(t):
    u = t.keys("MENU 0 1 7")
    t.eq(u.names(), ["Profile", "Floor margin", "Level step", "RSSI hyst", "Noise open", "Noise close", "Noise ceiling"], "profile controls")
    before = u.sel["value"]
    u = t.keys("RIGHT")
    t.check(u.sel["value"] != before, "profile cycles", u.sel)
    u = t.keys("RIGHT")
    t.eq(u.sel["value"], before, "second step restores profile")
    t.home()
    u = t.keys("MENU 0 1 8")
    t.eq(u.names(), ["Settle time", "Open confirm", "Close confirm", "Minimum open"], "timing controls")
    t.home()
    u = t.keys("MENU 0 1 9")
    t.eq(u.names(), ["Learn noise", "Learn time", "Reset noise floors", "Noise floor live"], "learning controls")
    u = t.keys("4")
    t.eq(u.title, "SQL floor", "live reference page")
    t.keys("BACK")
