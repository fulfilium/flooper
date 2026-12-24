// The built page in a browser whose microphone is a file, for each file of scenes.

import { serveSite, type Suite, suite } from "../harness/harness"

export const built = async (name: string): Promise<Suite & { readonly address: string }> => {
  const site = process.env["FLOOPER_SITE"]
  if (site === undefined) throw new Error("FLOOPER_SITE names no built page: run scripts/scene.sh")
  const microphone = ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", `--use-file-for-fake-audio-capture=${site}/stepped/microphone.wav`]
  return { ...(await suite(name, undefined, microphone)), address: await serveSite(site) }
}
