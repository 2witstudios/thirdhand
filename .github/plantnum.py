"""Puts a fault into the hands: every file has the same number. The row on another file in its place has to notice it."""
p = "crates/windows/src/files.rs"; t = open(p, encoding="utf8", newline="").read(); a = "Some((all.VolumeSerialNumber, u128::from_le_bytes(all.FileId.Identifier)))"
assert t.count(a) == 1; open(p, "w", encoding="utf8", newline="").write(t.replace(a, "Some((all.VolumeSerialNumber, u128::from_le_bytes(all.FileId.Identifier) * 0))"))
