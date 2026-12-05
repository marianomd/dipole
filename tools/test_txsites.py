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

if __name__ == '__main__': unittest.main()
