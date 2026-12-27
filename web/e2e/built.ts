// The built page in a browser whose microphone is a file, for each file of scenes.

import { serveSite, type Suite, suite } from "../harness/harness"

type Built = Suite & {
  readonly address: string
  /** From now on the browser answers who asks for the microphone with this, a script that gives a promise. */
  readonly microphone: (answer: string) => Promise<void>
}

/** `flags` are Chromium's own, beside those of the microphone. */
export const built = async (name: string, flags: readonly string[] = []): Promise<Built> => {
  const site = process.env["FLOOPER_SITE"]
  if (site === undefined) throw new Error("FLOOPER_SITE names no built page: run scripts/scene.sh")
  const microphone = ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", `--use-file-for-fake-audio-capture=${site}/stepped/microphone.wav`]
  const opened = await suite(name, undefined, [...microphone, ...flags])
  return {
    ...opened,
    address: await serveSite(site),
    microphone: answer => opened.page.evaluate(`void (navigator.mediaDevices.getUserMedia = () => ${answer})`),
  }
}
