# packing

Bytes: compression, PNG and JPEG, ZIP, saved files, QR codes.

Files: crates/core/src/{deflate,image,pack,zip,qr}.rs
Uses: data

## Rules

- **packing.deflate** What is compressed comes back the same.
- **packing.png** PNG files are read as PngSuite asks, and damaged ones are refused.
- **packing.saved** A packed document comes back the same. One that was damaged or made by a newer version is refused with words.
- **packing.qr** A QR code can be read by a reader. (No test: codes were read by hand with phones and zbar, and no reader is part of the tests)

## Why so, and what is weak

ZIP64 and encrypted archives aren’t read. The QR code is the one part here that a test should cover and doesn’t.
