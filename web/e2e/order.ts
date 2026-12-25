// An order to the audio thread, as its bytes, for the script of a page that has no program: the sample, the press, and the
// strings, which are never late. `order(0, STRINGS)` chooses them.

export const ORDER = `
  const [RECORD, OVERDUB, PLAY, UNDO, STRINGS] = [0, 2, 3, 5, 9]
  const order = (at, press) => {
    const bytes = new DataView(new ArrayBuffer(13))
    bytes.setBigUint64(0, BigInt(at), true)
    bytes.setUint8(8, press)
    bytes.setUint32(9, 0xffffffff, true)
    return new Uint8Array(bytes.buffer)
  }`
