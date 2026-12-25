// The built page in a browser whose microphone is a file, for each file of scenes.

import { serveSite, type Suite, suite } from "../harness/harness"

/** `flags` are Chromium's own, beside those of the microphone. */
export const built = async (name: string, flags: readonly string[] = []): Promise<Suite & { readonly address: string }> => {
  const site = process.env["FLOOPER_SITE"]
  if (site === undefined) throw new Error("FLOOPER_SITE names no built page: run scripts/scene.sh")
  const microphone = ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", `--use-file-for-fake-audio-capture=${site}/stepped/microphone.wav`]
  return { ...(await suite(name, undefined, [...microphone, ...flags])), address: await serveSite(site) }
}
