from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from field_profile import FormatError, decode_frame_bytes, encode_frame_bytes, get_varint


class Varint(unittest.TestCase):
    def test_frame_count_requires_canonical_uleb128(self):
        empty = encode_frame_bytes([])
        self.assertEqual(decode_frame_bytes(empty), ([], [], 0))
        with self.assertRaisesRegex(FormatError, "non-canonical varint"):
            decode_frame_bytes(empty[:1] + b"\x80\x00" + empty[2:])
        for encoded in (b"\x81\x00", b"\xff" * 8 + b"\x80\x00"):
            with self.subTest(encoded=encoded), self.assertRaisesRegex(FormatError, "non-canonical varint"):
                get_varint(encoded, 0)
        self.assertEqual(get_varint(b"\x80\x01", 0), (128, 2))
        self.assertEqual(get_varint(b"\xff" * 9 + b"\x01", 0), (2**64 - 1, 10))
