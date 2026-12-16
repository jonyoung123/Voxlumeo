/** Decode a hash ("#Privacy") to a lower-case value; "" for none or malformed input. */
export function readHashValue(hash: string): string {
  try {
    return decodeURIComponent(hash.replace(/^#/, "")).trim().toLowerCase();
  } catch {
    return ""; // malformed escape sequence in a hand-edited URL
  }
}
