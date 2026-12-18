import struct
import unittest
from txsites import parse_sites, position
from mkstations import pack

class TransmitterSites(unittest.TestCase):
    def test_codes_defaults_relays_and_ambiguity(self):
        sites = parse_sites(b'''   IV) Transmitter site codes.
   TST: Main 10N00-020E00
        a-Other 11S30'00"-021W15'00"
        x-Several 10N00-020E00 and 11N00-021E00
   RLY: r-Relay 30N00-040E00
''')
        self.assertEqual(position(sites, 'TST', ''), (100000000, 200000000))
        self.assertEqual(position(sites, 'TST', 'a'), (-115000000, -212500000))
        self.assertEqual(position(sites, 'TST', '/RLY-r'), (300000000, 400000000))
        self.assertIsNone(position(sites, 'TST', 'x'))
        self.assertIsNone(position(sites, 'UNKNOWN', ''))
        self.assertEqual(parse_sites(b'   TST: Bad 10N99-020E00\n'), {})

    def test_packer_keeps_programmes_with_conflicting_sites_unlocated(self):
        raw = b'kHz;Time(UTC);Days;ITU;Station;Lng;Target;Remarks;P;Start;Stop;\n'
        raw += b'6000;0000-2400;;TST;Sample;E;Eu;a;1;;;\n'
        raw += b'6000;0000-2400;;TST;Sample;E;Eu;b;1;;;\n'
        raw += b'7000;0000-2400;;TST;Other;E;Eu;/RLY-r;1;;;\n'
        sites = {'TST/a': [100000000,200000000], 'TST/b': [110000000,210000000], 'RLY/r': [300000000,400000000]}
        body, meta = pack(raw, 'b26', sites)
        self.assertEqual(meta['rows'], 2)
        self.assertEqual(meta['located_rows'], 1)
        magic, at, count, version, bits, size, reserved = struct.unpack('<4sIHBBHH', body[-16:])
        self.assertEqual((magic,count,version,bits,size,reserved), (b'HFGL',1,1,1,1,0))
        self.assertEqual(struct.unpack_from('<ii', body, at), (300000000,400000000))
        self.assertEqual(body[at+8], 2)

class StationServices(unittest.TestCase):
    def test_all_categories_and_missing_languages_keep_their_schedules(self):
        raw = b'kHz;Time(UTC);Days;ITU;Station;Lng;Target;Remarks;P;Start;Stop;\n'
        for i, category in enumerate(['', '-CW', '-HF', '-TY', '-TS', '-MX']):
            raw += f'{4000+i};1000-1200;Mo,We;TST;Service {i};{category};Eu;;1;;;\n'.encode()
        body, meta = pack(raw, 'b26')
        self.assertEqual(meta['rows'], 6)
        self.assertEqual(body[4:6], b'\2\0')
        self.assertIn(b'Mo,We|CW\0', body)
        self.assertIn(b'Mo,We|USB\0', body)
        self.assertIn(b'Mo,We\0', body)
        self.assertLessEqual(len(body) + 32, 0x18000)

    def test_buzzer_alias_and_sideband_are_not_lost_without_a_language(self):
        raw = b'kHz;Time(UTC);Days;ITU;Station;Lng;Target;Remarks;P;Start;Stop;\n4625;0000-2400;;RUS;The Buzzer;;RUS;B2;1;;;\n'
        body, meta = pack(raw, 'b26')
        self.assertEqual(meta['rows'], 1)
        self.assertIn(b'UVB-76 / The Buzzer\0', body)
        self.assertIn(b'|USB\0', body)

class ScheduleConsolidation(unittest.TestCase):
    def test_overlap_adjacency_and_overnight_keep_disjoint_windows_and_frequencies(self):
        raw = b'kHz;Time(UTC);Days;ITU;Station;Lng;Target;Remarks;P;Start;Stop;\n'
        for freq, window in [(6000,'2300-0100'),(6000,'2330-0200'),(6000,'2200-2300'),(6000,'1000-1100'),(7000,'2300-0100')]:
            raw += f'{freq};{window};;TST;Sample;E;Eu;;1;;;\n'.encode()
        body, meta = pack(raw, 'b26')
        self.assertEqual(meta['rows'], 3)
        at = struct.unpack_from('<I', body, 24)[0]
        rows=[]
        for i in range(meta['rows']):
            w=struct.unpack_from('<Q',body,64+i*8)[0];f=int.from_bytes(body[at+(w&2047)*3:at+(w&2047)*3+3],'little')
            rows.append((f,(w>>11)&2047,(w>>22)&2047))
        self.assertEqual(rows,[(600000,600,660),(600000,1320,120),(700000,1380,60)])

    def test_distinct_languages_calendars_dates_modes_and_sites_are_not_dropped(self):
        header='kHz;Time(UTC);Days;ITU;Station;Lng;Target;Remarks;P;Start;Stop;\n'
        for tail in [('E','Tu','','1','',''),('S','Mo','','1','',''),('E','USB','','1','',''),('E','Mo','','6','0111','3011'),('E','Mo','b','1','','')]:
            base='6000;1000-1200;Mo;TST;Sample;E;Eu;a;1;;;\n'
            lang,rule,site,kind,start,end=tail
            other=f'6000;1100-1300;{rule};TST;Sample;{lang};Eu;{site or "a"};{kind};{start};{end};\n'
            sites={'TST/a':[100000000,200000000],'TST/b':[110000000,200000000]}
            _,meta=pack((header+base+other).encode(),'b26',sites)
            self.assertEqual(meta['rows'],2,tail)

    def test_overnight_weekday_anchors_cannot_be_merged_across_the_day_boundary(self):
        raw=b'kHz;Time(UTC);Days;ITU;Station;Lng;Target;Remarks;P;Start;Stop;\n6000;2300-0100;Mo;TST;Sample;E;Eu;;1;;;\n6000;0000-0200;Mo;TST;Sample;E;Eu;;1;;;\n'
        _,meta=pack(raw,'b26');self.assertEqual(meta['rows'],2)

if __name__ == '__main__': unittest.main()
