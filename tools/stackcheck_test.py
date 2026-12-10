"""Regression checks for the canvas paths used by stackcheck.py."""
import unittest

from stackcheck import NOT_UNDER, deepest


class DrawingPaths(unittest.TestCase):
    def test_recording_and_offscreen_bands_do_not_stack(self):
        funcs = {
            0: dict(name="ui", frame=64, calls={1}),
            1: dict(name="6canvas5fresh", frame=3552, calls={2, 4}),
            2: dict(name="draw", frame=1800, calls={3}),
            3: dict(name="6canvas8band_out", frame=3992, calls={4}),
            4: dict(name="replay", frame=144, calls={5}),
            5: dict(name="6canvas8band_rec", frame=3912, calls=set()),
        }
        self.assertEqual(deepest(funcs, 0, not_under=NOT_UNDER)[0], 7672)
        self.assertGreater(deepest(funcs, 0)[0], 13000)

    def test_an_unrelated_large_frame_still_counts(self):
        funcs = {
            0: dict(name="ui", frame=64, calls={1}),
            1: dict(name="large_work", frame=25000, calls=set()),
        }
        self.assertEqual(deepest(funcs, 0, not_under=NOT_UNDER)[0], 25064)


if __name__ == "__main__":
    unittest.main()
