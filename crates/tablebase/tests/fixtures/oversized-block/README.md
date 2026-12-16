`KRvKN.rtbw` retains the first 4,096 bytes and the last 16 bytes of
`verification/fixtures/syzygy/KRvKN.rtbw`. Byte 11 changes from 6 to 16. The file
keeps the Syzygy size alignment and WDL magic. Even one declared
65,536-byte compressed block cannot fit in the 4,112-byte file.
