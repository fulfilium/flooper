// Why the browser gives the page no way to a device.

/** The person or the browser said no, or there is no way to such a device here. */
export type Lack = "Refused" | "Missing"

/** What it means that a browser was asked for a device and threw `no`. */
export const lack = ({ name }: DOMException): Lack => (name === "NotAllowedError" || name === "SecurityError" ? "Refused" : "Missing")
