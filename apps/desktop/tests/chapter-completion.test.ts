import { describe, expect, it } from "vitest";

import {
  completionIntro,
  completionWarning,
  previousVoiceLabel,
} from "../src/chapter-completion";
import type { ChapterProfile } from "../src/types";

const edgeProfile: ChapterProfile = {
  engine: "edge",
  voice_es: "es-MX-ClaudeNeural",
  voice_en: "en-US-AriaNeural",
};

const localProfile: ChapterProfile = {
  engine: "local",
  voice_es: "es_MX-claude-high",
  voice_en: "en_US-libritts_r-medium",
};

describe("previousVoiceLabel", () => {
  it("names the engine and voices that produced the chapter", () => {
    expect(previousVoiceLabel(localProfile)).toBe(
      "Sin conexión (CPU) · es_MX-claude-high / en_US-libritts_r-medium",
    );
    expect(previousVoiceLabel(edgeProfile)).toBe(
      "En línea (Edge) · es-MX-ClaudeNeural / en-US-AriaNeural",
    );
  });

  it("does not invent a voice for chapters rendered before the profile existed", () => {
    expect(previousVoiceLabel(null)).toBe("Voz sin registrar");
    expect(previousVoiceLabel({ engine: "edge", voice_es: null, voice_en: null })).toBe(
      "En línea (Edge)",
    );
  });
});

describe("completionIntro", () => {
  it("names the chapter, the previous voice and the current one", () => {
    expect(completionIntro("Capítulo 2", localProfile, "edge")).toBe(
      "«Capítulo 2» empezó a generarse con Sin conexión (CPU) · es_MX-claude-high / en_US-libritts_r-medium. La voz activa ahora es En línea (Edge).",
    );
  });
});

describe("completionWarning", () => {
  it("warns that finishing with Edge needs the network", () => {
    expect(completionWarning("finish", edgeProfile)).toContain("Necesita conexión");
    expect(completionWarning("finish", edgeProfile)).toContain("Microsoft Edge");
  });

  it("promises to keep the validated audio when finishing with a local voice", () => {
    expect(completionWarning("finish", localProfile)).toContain(
      "El audio ya generado no se toca",
    );
  });

  it("says exactly what restart deletes", () => {
    expect(completionWarning("restart", localProfile)).toContain(
      "Se borrará el audio ya generado de este capítulo",
    );
    expect(completionWarning("restart", localProfile)).toContain(
      "El resto de capítulos no cambia",
    );
  });
});
