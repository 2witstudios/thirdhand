import pathlib,shutil
shutil.copy("probe/real.rs","crates/windows/tests/real.rs")
p=pathlib.Path("crates/windows/Cargo.toml");t=p.read_bytes().decode().replace("\r\n","\n")
p.write_text(t.replace('[[test]]\nname = "question"\n','[[test]]\nname = "question"\n\n[[test]]\nname = "real"\n'),newline="\n")
