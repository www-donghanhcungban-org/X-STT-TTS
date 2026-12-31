// Set SPEECH_PROFILE to the profile the speech server runs: compact (default), bilingual or vi-cpu.
const compact = () => (process.env.SPEECH_PROFILE || 'compact') === 'compact'

// Server-only provider. Keep DHCB's quota, input validation, cache and encryption.
async function request(path, body, json = false) {
  const key = process.env.SPEECH_API_KEY
  const base = process.env.SPEECH_URL
  if (!key || !base) throw new Error('Missing speech service configuration')
  const headers = { Authorization: 'Bearer ' + key }
  if (json) headers['Content-Type'] = 'application/json'
  const response = await fetch(new URL('/v1/audio/' + path, base), {
    method: 'POST', headers, body, redirect: 'error', signal: AbortSignal.timeout(45000),
  })
  if (!response.ok) throw new Error('Speech service HTTP ' + response.status)
  return response
}

/** @param {ArrayBuffer} audio @param {string} mime @param {'vi'|'en'} lang */
export async function transcribeAudio(audio, mime, lang) {
  const form = new FormData()
  form.set('file', new Blob([audio], { type: mime || 'audio/webm' }), 'audio')
  form.set('language', lang)
  const zipformer = lang === 'vi' && process.env.SPEECH_ZIPFORMER === '1'
  // The compact server picks the model for the language: TinyASR, or Whisper for English when enabled.
  if (!compact()) form.set('model', zipformer ? 'zipformer-vi' : 'whisper-1')
  form.set('response_format', 'json')
  const result = await (await request('transcriptions', form)).json()
  if (typeof result?.text !== 'string') throw new Error('Invalid transcript')
  return result.text.trim()
}

/** @param {string} text @param {'vi'|'en'} lang */
export async function generateAudio(text, lang) {
  const voices = compact() ? { vi: 'dl-bich-tinh', en: 'dl-nora-grant' } : { vi: 'vi-vais', en: 'af_heart' }
  const voice = lang === 'vi' ? voices.vi : voices.en
  const response = await request('speech', JSON.stringify({
    model: 'x-tts', voice, input: text, response_format: 'mp3',
  }), true)
  if (response.headers.get('content-type') !== 'audio/mpeg') throw new Error('Invalid audio type')
  const audio = await response.arrayBuffer()
  if (!audio.byteLength) throw new Error('Empty audio')
  return audio
}
