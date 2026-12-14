/**
 * Attribution shown inside the app.
 *
 * The full text lives in `THIRD_PARTY_LICENSES.md`; this module only carries the
 * short notices that must stay visible to the user: the project license, the two
 * offline voices with their data licenses, the inference engine, and the MP3
 * encoder.
 */
export interface LicenseNotice {
  /** Component or work being attributed. */
  component: string;
  /** SPDX identifier or a short description of the terms. */
  license: string;
  /** What it does and where it comes from. */
  detail: string;
}

/** License of Sonovia as a whole. */
export const PROJECT_LICENSE = "GPL-3.0-or-later";

/** Notices rendered in the licenses dialog. */
export const LICENSE_NOTICES: readonly LicenseNotice[] = [
  {
    component: "Sonovia",
    license: PROJECT_LICENSE,
    detail:
      "El programa completo es software libre bajo la GNU GPL v3 o posterior. El código fuente está en github.com/carlosgarcia-tech/sonovia.",
  },
  {
    component: "es_MX-claude-high",
    license: "Apache-2.0",
    detail:
      "Voz local en español. Modelo VITS de Piper publicado por k2-fsa/sherpa-onnx; datos de HirCoir/Piper-TTS-Spanish.",
  },
  {
    component: "en_US-libritts_r-medium",
    license: "CC BY 4.0",
    detail:
      "Voz local en inglés. Modelo VITS de Piper entrenado con LibriTTS-R (OpenSLR 141). Atribución: LibriTTS-R, CC BY 4.0.",
  },
  {
    component: "sherpa-onnx",
    license: "Apache-2.0",
    detail: "Motor de inferencia local. Incluye ONNX Runtime, bajo licencia MIT.",
  },
  {
    component: "espeak-ng",
    license: "GPL-3.0-or-later",
    detail:
      "Fonemizador y datos espeak-ng-data que acompañan a las voces locales.",
  },
  {
    component: "siriwave",
    license: "MIT",
    detail:
      "Onda de audio de la interfaz, versión 2.4.0, de Flavio De Stefano (kopiro/siriwave).",
  },
  {
    component: "Tipografías (@fontsource)",
    license: "OFL-1.1 / Apache-2.0",
    detail:
      "Bricolage Grotesque, Cinzel, Figtree, JetBrains Mono, Rajdhani y UnifrakturCook (OFL-1.1); Roboto Slab (Apache-2.0). Van empaquetadas, sin conexión.",
  },
  {
    component: "LAME (mp3lame-encoder)",
    license: "LGPL-3.0",
    detail: "Codificador MP3 de los fragmentos generados sin conexión.",
  },
  {
    component: "Edge TTS",
    license: "Servicio de Microsoft",
    detail:
      "La voz en línea usa el servicio Edge de Microsoft y necesita internet. La GPL cubre el código de Sonovia, no el servicio.",
  },
];

/** Paints the notices as a description list. */
export function renderLicenseNotices(
  container: HTMLElement,
  notices: readonly LicenseNotice[] = LICENSE_NOTICES,
): void {
  const list = document.createElement("dl");
  list.className = "license-list";
  for (const notice of notices) {
    const term = document.createElement("dt");
    term.textContent = `${notice.component} · ${notice.license}`;
    const description = document.createElement("dd");
    description.textContent = notice.detail;
    list.append(term, description);
  }
  container.replaceChildren(list);
}
