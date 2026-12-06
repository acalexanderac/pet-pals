import type { PetRecipe } from './types';

export type AiProviderId = 'gemini' | 'openai' | 'openrouter' | 'anthropic';

export interface AiMatchRequest {
  provider: AiProviderId;
  apiKey: string;
  model: string;
  photoDataUrl: string; // data:image/jpeg;base64,...
}

export const DEFAULT_MODELS: Record<AiProviderId, string> = {
  gemini: 'gemini-2.5-flash',
  openai: 'gpt-4o-mini',
  openrouter: 'google/gemini-2.5-flash',
  anthropic: 'claude-3-5-haiku-latest',
};

const SYSTEM_PROMPT = `You analyze a pet photo and return ONLY valid JSON (no markdown fences) describing the pet for a 48x48 pixel-art parametric rig.
Return exactly this JSON shape:
{
  "name": "short cute name if not obvious, e.g. Mochi",
  "species": "fluffy_dog" | "sleek_dog" | "cat",
  "ears": "floppy" | "pointy" | "round",
  "tail": "curl" | "plume" | "bob",
  "pattern": "muzzle_paws" | "solid" | "tuxedo" | "socks" | "blaze" | "saddle" | "calico" | "spotted" | "tabby",
  "primaryHex": "#RRGGBB main fur color",
  "secondaryHex": "#RRGGBB muzzle/chest/paws/belly color",
  "markingHex": "#RRGGBB spots/stripes/saddle/ear accent color",
  "eyeHex": "#RRGGBB eye color",
  "accessory": "none" | "collar" | "bandana" | "bow" | "sprout",
  "collarHex": "#RRGGBB collar/accessory color if wearing one, else nice accent",
  "personality": "velcro" | "chill" | "gremlin"
}`;

function parseJsonFromText(text: string): Partial<PetRecipe> {
  const cleaned = text
    .trim()
    .replace(/^```json\s*/i, '')
    .replace(/^```\s*/i, '')
    .replace(/```$/i, '')
    .trim();
  const start = cleaned.indexOf('{');
  const end = cleaned.lastIndexOf('}');
  if (start < 0 || end <= start) {
    throw new Error('Model response did not contain JSON');
  }
  const obj = JSON.parse(cleaned.slice(start, end + 1)) as Record<string, unknown>;
  const out: Partial<PetRecipe> = {};
  if (typeof obj.name === 'string' && obj.name.trim()) out.name = obj.name.trim().slice(0, 24);
  if (obj.species === 'fluffy_dog' || obj.species === 'sleek_dog' || obj.species === 'cat') {
    out.species = obj.species;
  }
  if (obj.ears === 'floppy' || obj.ears === 'pointy' || obj.ears === 'round') out.ears = obj.ears;
  if (obj.tail === 'curl' || obj.tail === 'plume' || obj.tail === 'bob') out.tail = obj.tail;
  const patterns = ['muzzle_paws', 'solid', 'tuxedo', 'socks', 'blaze', 'saddle', 'calico', 'spotted', 'tabby'];
  if (typeof obj.pattern === 'string' && patterns.includes(obj.pattern)) {
    out.pattern = obj.pattern as PetRecipe['pattern'];
  }
  const hexOk = (v: unknown): v is string => typeof v === 'string' && /^#[0-9a-fA-F]{6}$/.test(v);
  if (hexOk(obj.primaryHex)) out.primaryHex = obj.primaryHex;
  if (hexOk(obj.secondaryHex)) out.secondaryHex = obj.secondaryHex;
  if (hexOk(obj.markingHex)) out.markingHex = obj.markingHex;
  if (hexOk(obj.eyeHex)) out.eyeHex = obj.eyeHex;
  if (hexOk(obj.collarHex)) out.collarHex = obj.collarHex;
  const accs = ['none', 'collar', 'bandana', 'bow', 'sprout'];
  if (typeof obj.accessory === 'string' && accs.includes(obj.accessory)) {
    out.accessory = obj.accessory as PetRecipe['accessory'];
  }
  if (obj.personality === 'velcro' || obj.personality === 'chill' || obj.personality === 'gremlin') {
    out.personality = obj.personality;
  }
  return out;
}

/**
 * Optional BYO AI Mode A (Vision -> Traits JSON) executed directly from the browser.
 * Only called when the user explicitly enters their own API key and clicks Analyze.
 */
export async function matchPetWithByoAi(req: AiMatchRequest): Promise<Partial<PetRecipe>> {
  const key = req.apiKey.trim();
  if (!key) throw new Error('Please enter your provider API key.');
  const comma = req.photoDataUrl.indexOf(',');
  const base64 = comma >= 0 ? req.photoDataUrl.slice(comma + 1) : req.photoDataUrl;
  const mime = req.photoDataUrl.match(/^data:(image\/[a-zA-Z0-9+.-]+);/)?.[1] ?? 'image/jpeg';

  if (req.provider === 'gemini') {
    const url = `https://generativelanguage.googleapis.com/v1beta/models/${encodeURIComponent(req.model)}:generateContent`;
    const res = await fetch(url, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'x-goog-api-key': key,
      },
      body: JSON.stringify({
        contents: [
          {
            parts: [
              { text: SYSTEM_PROMPT },
              { inlineData: { mimeType: mime, data: base64 } },
            ],
          },
        ],
        generationConfig: { responseMimeType: 'application/json', temperature: 0.2 },
      }),
    });
    if (!res.ok) throw new Error(`Gemini error (${res.status}): ${await res.text()}`);
    const data = (await res.json()) as {
      candidates?: Array<{ content?: { parts?: Array<{ text?: string }> } }>;
    };
    const text = data.candidates?.[0]?.content?.parts?.[0]?.text ?? '';
    return parseJsonFromText(text);
  }

  if (req.provider === 'anthropic') {
    const res = await fetch('https://api.anthropic.com/v1/messages', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'x-api-key': key,
        'anthropic-version': '2023-06-01',
        'anthropic-dangerous-direct-browser-access': 'true',
      },
      body: JSON.stringify({
        model: req.model,
        max_tokens: 400,
        messages: [
          {
            role: 'user',
            content: [
              { type: 'image', source: { type: 'base64', media_type: mime, data: base64 } },
              { type: 'text', text: SYSTEM_PROMPT },
            ],
          },
        ],
      }),
    });
    if (!res.ok) throw new Error(`Anthropic error (${res.status}): ${await res.text()}`);
    const data = (await res.json()) as { content?: Array<{ text?: string }> };
    return parseJsonFromText(data.content?.[0]?.text ?? '');
  }

  // OpenAI direct or OpenRouter (OpenAI-compatible Chat Completions with vision)
  const endpoint =
    req.provider === 'openrouter'
      ? 'https://openrouter.ai/api/v1/chat/completions'
      : 'https://api.openai.com/v1/chat/completions';

  const res = await fetch(endpoint, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${key}`,
    },
    body: JSON.stringify({
      model: req.model,
      temperature: 0.2,
      messages: [
        {
          role: 'user',
          content: [
            { type: 'text', text: SYSTEM_PROMPT },
            { type: 'image_url', image_url: { url: req.photoDataUrl } },
          ],
        },
      ],
    }),
  });
  if (!res.ok) throw new Error(`${req.provider} error (${res.status}): ${await res.text()}`);
  const data = (await res.json()) as {
    choices?: Array<{ message?: { content?: string } }>;
  };
  return parseJsonFromText(data.choices?.[0]?.message?.content ?? '');
}
