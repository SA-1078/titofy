#version 460 core
#include <flutter/runtime_effect.glsl>

// Titofy — Espectro Espejo Cristalino (GPU GLSL Fragment Shader)
// Rediseño desde cero:
//  - Eje cristalino centrado con 64 barras finas con núcleo de cristal y puntas luminosas
//  - Reflejo óptico difuminado tipo espejo debajo del eje central
//  - Dos ondas de energía suaves trazadas sobre el espectro STFT real de 32 bandas
//  - Resplandor atmosférico elíptico afinado para modo oscuro y modo claro
//  - Todo en 1 sola llamada `canvas.drawRect` (0 blur passes, 0 allocations)

uniform vec2 uSize;       // 0..1
uniform vec4 uMetrics;    // 2..5: x=bassPulse, y=snarePulse, z=energy, w=isDark
uniform vec4 uAnim;       // 6..9: x=time, y=hatPulse, z=unused, w=unused
uniform vec3 uCore;       // 10..12 (centro / graves)
uniform vec3 uMid;        // 13..15 (medios / voz y melodía)
uniform vec3 uEdge;       // 16..18 (extremos / agudos y aire)

// 32 bandas simétricas (0 = sub-bajo central, 31 = agudos extremos)
uniform vec4 uBars0;      // 19..22
uniform vec4 uBars1;      // 23..26
uniform vec4 uBars2;      // 27..30
uniform vec4 uBars3;      // 31..34
uniform vec4 uBars4;      // 35..38
uniform vec4 uBars5;      // 39..42
uniform vec4 uBars6;      // 43..46
uniform vec4 uBars7;      // 47..50

// 32 picos suaves simétricos
uniform vec4 uPeaks0;     // 51..54
uniform vec4 uPeaks1;     // 55..58
uniform vec4 uPeaks2;     // 59..62
uniform vec4 uPeaks3;     // 63..66
uniform vec4 uPeaks4;     // 67..70
uniform vec4 uPeaks5;     // 71..74
uniform vec4 uPeaks6;     // 75..78
uniform vec4 uPeaks7;     // 79..82

out vec4 fragColor;

float pickComp(vec4 v, int c) {
  if (c == 0) return v.x;
  if (c == 1) return v.y;
  if (c == 2) return v.z;
  return v.w;
}

float getBar(int idx) {
  int g = idx / 4;
  int c = idx - g * 4;
  if (g == 0) return pickComp(uBars0, c);
  if (g == 1) return pickComp(uBars1, c);
  if (g == 2) return pickComp(uBars2, c);
  if (g == 3) return pickComp(uBars3, c);
  if (g == 4) return pickComp(uBars4, c);
  if (g == 5) return pickComp(uBars5, c);
  if (g == 6) return pickComp(uBars6, c);
  return pickComp(uBars7, c);
}

float getPeak(int idx) {
  int g = idx / 4;
  int c = idx - g * 4;
  if (g == 0) return pickComp(uPeaks0, c);
  if (g == 1) return pickComp(uPeaks1, c);
  if (g == 2) return pickComp(uPeaks2, c);
  if (g == 3) return pickComp(uPeaks3, c);
  if (g == 4) return pickComp(uPeaks4, c);
  if (g == 5) return pickComp(uPeaks5, c);
  if (g == 6) return pickComp(uPeaks6, c);
  return pickComp(uPeaks7, c);
}

// Muestreo continuo y suave del espectro real de 32 bandas (espejado desde el centro)
float sampleContinuousSpectrum(float distFromCenter01) {
  float f = clamp(distFromCenter01, 0.0, 1.0) * 31.0;
  int i0 = int(floor(f));
  int i1 = (i0 < 31) ? (i0 + 1) : 31;
  float frac = f - float(i0);
  // Smoothstep interpolado para curvas sedosas tipo aurora
  float s = frac * frac * (3.0 - 2.0 * frac);
  return mix(getBar(i0), getBar(i1), s);
}

// Gradiente armónico curado: centro (uCore) -> medios (uMid) -> extremos (uEdge)
vec3 sampleCrystalPalette(float distFromCenter01) {
  float d = clamp(distFromCenter01, 0.0, 1.0);
  if (d < 0.48) {
    return mix(uCore, uMid, smoothstep(0.0, 0.48, d));
  }
  return mix(uMid, uEdge, smoothstep(0.48, 1.0, d));
}

float sdRoundedBox(vec2 p, vec2 b, float r) {
  vec2 q = abs(p) - b + vec2(r);
  return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

vec4 blendOver(vec4 srcPremul, vec4 dstPremul) {
  return srcPremul + dstPremul * (1.0 - srcPremul.a);
}

void main() {
  vec2 px = FlutterFragCoord().xy;
  float w = max(uSize.x, 1.0);
  float h = max(uSize.y, 1.0);

  float bassPulse = uMetrics.x;
  float snarePulse = uMetrics.y;
  float energy = uMetrics.z;
  float isDark = uMetrics.w;
  float time = uAnim.x;
  float hatPulse = uAnim.y;

  // Escenario centrado con aire limpio arriba (controles) y abajo (letra flotante)
  float axisY = h * 0.54;
  float maxUp = h * 0.34;
  float maxDown = h * 0.195;

  // Márgenes laterales elegantes (el espectro ocupa 88 % del ancho)
  float marginX = max(24.0, w * 0.06);
  float spanW = max(120.0, w - marginX * 2.0);
  float uSpan = clamp((px.x - marginX) / spanW, 0.0, 1.0);
  float distCenter = abs(uSpan * 2.0 - 1.0); // 0 en centro, 1 en extremos
  float edgeFade = smoothstep(0.0, 0.08, uSpan) * (1.0 - smoothstep(0.92, 1.0, uSpan));

  vec4 acc = vec4(0.0);

  // ── 1. Resplandor atmosférico elíptico centrado en el eje espejo ───────────
  {
    vec2 rel = (px - vec2(w * 0.5, axisY)) /
               vec2(spanW * (0.48 + bassPulse * 0.10), h * (0.30 + bassPulse * 0.07));
    float dGlow = length(rel);
    float amb = exp(-dGlow * dGlow * 1.85);
    float ambStrength = (0.08 + energy * 0.16 + bassPulse * 0.16) * mix(0.45, 1.0, isDark);
    float ambAlpha = clamp(amb * ambStrength, 0.0, 0.42);
    if (ambAlpha > 0.002) {
      vec3 ambCol = mix(uCore, uEdge, clamp(dGlow * 0.75, 0.0, 1.0));
      acc = blendOver(vec4(ambCol * ambAlpha, ambAlpha), acc);
    }
  }

  // ── 2. Ondas de energía suaves impulsadas por las 32 bandas reales ─────────
  {
    float specSmooth = sampleContinuousSpectrum(distCenter);
    float specWide = 0.5 * sampleContinuousSpectrum(clamp(distCenter - 0.06, 0.0, 1.0)) +
                     0.5 * sampleContinuousSpectrum(clamp(distCenter + 0.06, 0.0, 1.0));
    float envWave = (0.45 + 0.55 * (1.0 - distCenter * 0.45)) * edgeFade;

    // Onda principal (melodía + graves)
    float undulation1 = sin(uSpan * 10.0 - time * 1.6) * 0.035 +
                        cos(uSpan * 5.5 + time * 1.1) * 0.025;
    float waveH1 = max(6.0, (specSmooth * 0.72 + specWide * 0.28 + undulation1 * (0.4 + energy)) *
                            maxUp * 0.76) * envWave;

    // Onda secundaria (armónicos + brillo)
    float undulation2 = sin(uSpan * 15.0 + time * 2.2) * 0.04;
    float waveH2 = max(4.0, (specWide * 0.62 + hatPulse * 0.18 + undulation2 * (0.35 + energy)) *
                            maxUp * 0.54) * envWave;

    vec3 waveCol1 = sampleCrystalPalette(distCenter);
    vec3 waveCol2 = sampleCrystalPalette(clamp(distCenter + 0.25, 0.0, 1.0));

    if (px.y <= axisY) {
      float dy = axisY - px.y;

      // Velo cristalino suave bajo la onda 1
      float fill1 = (1.0 - smoothstep(waveH1 - 2.0, waveH1 + 3.0, dy)) *
                    smoothstep(0.0, 10.0, dy) *
                    mix(0.35, 1.0, dy / max(waveH1, 1.0));
      float aFill1 = fill1 * (0.09 + energy * 0.08) * mix(0.65, 1.0, isDark);
      if (aFill1 > 0.002) {
        acc = blendOver(vec4(waveCol1 * aFill1, aFill1), acc);
      }

      // Cresta luminosa fina de la onda 1
      float dLine1 = abs(dy - waveH1);
      float line1 = exp(-dLine1 * 0.65) * (0.32 + snarePulse * 0.25) * envWave * mix(0.65, 1.0, isDark);
      if (line1 > 0.002) {
        vec3 crestCol = mix(waveCol1, vec3(1.0), isDark * 0.35);
        acc = blendOver(vec4(crestCol * line1, line1), acc);
      }

      // Cresta secundaria delicada (onda 2)
      float dLine2 = abs(dy - waveH2);
      float line2 = exp(-dLine2 * 0.80) * (0.20 + hatPulse * 0.22) * envWave * mix(0.55, 0.90, isDark);
      if (line2 > 0.002) {
        acc = blendOver(vec4(waveCol2 * line2, line2), acc);
      }
    } else {
      // Eco especular difuminado de las ondas debajo del eje espejo
      float dy = px.y - axisY;
      float reflFade = exp(-dy / max(maxDown * 0.52, 1.0));
      float reflWaveH = waveH1 * 0.54;
      float rFill = (1.0 - smoothstep(reflWaveH - 4.0, reflWaveH + 8.0, dy)) * reflFade;
      float aRefl = rFill * (0.07 + energy * 0.06) * mix(0.55, 1.0, isDark);
      if (aRefl > 0.002) {
        acc = blendOver(vec4(waveCol1 * aRefl, aRefl), acc);
      }
    }
  }

  // ── 3. Geometría de 64 barras finas cristalinas + reflejo espejo ───────────
  const float COUNT = 64.0;
  float stepW = spanW / COUNT;
  // Barras esbeltas (46 % del paso) con aire limpio entre ellas
  float barW = clamp(stepW * 0.46, 2.2, 7.5);
  float corner = barW * 0.5;

  // ── 3-pre. Halo neón y destello de punta (independientes del límite de columna)
  // El halo (hasta ~14 px) y el destello se extienden más allá del paso de
  // columna: se acumulan las contribuciones de las columnas vecinas (-1..+1)
  // para que no haya costuras verticales cuando los graves son altos.
  float haloIdx0 = floor((px.x - marginX) / stepW);
  if (px.y <= axisY + 1.0) {
    for (int k = -1; k <= 1; k++) {
      float j = haloIdx0 + float(k);
      if (j < 0.0 || j >= COUNT) continue;
      int bandJ = (j < 32.0) ? int(31.0 - j) : int(j - 32.0);
      float dJ = float(bandJ) / 31.0;
      float levelJ = clamp(getBar(bandJ), 0.02, 1.0);
      float wingJ = 0.82 + 0.18 * (1.0 - dJ * dJ);
      float barHJ = max(5.0, levelJ * maxUp * wingJ);
      float cxJ = marginX + (j + 0.5) * stepW;
      float topJ = axisY - barHJ;
      vec3 colJ = sampleCrystalPalette(dJ);

      vec2 bCenterJ = vec2(cxJ, (topJ + axisY + corner) * 0.5);
      vec2 bHalfJ = vec2(barW * 0.5, (barHJ + corner) * 0.5);
      float dBarJ = sdRoundedBox(px - bCenterJ, bHalfJ, corner);

      // Halo neón analítico alrededor de la barra fina
      float glowRad = 6.5 + bassPulse * 8.0;
      float glowStr = (0.14 + bassPulse * 0.26 + levelJ * 0.20) * mix(0.20, 0.78, isDark);
      float halo = exp(-max(dBarJ, 0.0) / glowRad) * glowStr;
      if (halo > 0.002) {
        float ha = clamp(halo, 0.0, 0.65);
        acc = blendOver(vec4(colJ * ha, ha), acc);
      }
    }
  }

  float rawIdx = floor((px.x - marginX) / stepW);
  if (rawIdx >= 0.0 && rawIdx < COUNT) {
    float idx = rawIdx;
    int bandIdx = (idx < 32.0) ? int(31.0 - idx) : int(idx - 32.0);
    float barDistCenter = float(bandIdx) / 31.0;

    float level = clamp(getBar(bandIdx), 0.02, 1.0);
    float peakLevel = clamp(getPeak(bandIdx), level, 1.0);

    // Envolvente sutil en los extremos para silueta elegante en ala
    float wing = 0.82 + 0.18 * (1.0 - barDistCenter * barDistCenter);
    float barH = max(5.0, level * maxUp * wing);
    float barCx = marginX + (idx + 0.5) * stepW;
    vec3 barCol = sampleCrystalPalette(barDistCenter);

    if (px.y <= axisY + 1.0) {
      // ── 3A. Barra superior cristalina (crece hacia arriba desde axisY) ────
      float barTop = axisY - barH;
      vec2 bCenter = vec2(barCx, (barTop + axisY + corner) * 0.5);
      vec2 bHalf = vec2(barW * 0.5, (barH + corner) * 0.5);
      float dBar = sdRoundedBox(px - bCenter, bHalf, corner);

      // Cuerpo de barra con filamento interno de cristal + punta luminosa
      float barMask = 1.0 - smoothstep(-0.65, 0.65, dBar);
      if (barMask > 0.001) {
        float vy = clamp((axisY - px.y) / max(barH, 1.0), 0.0, 1.0); // 0 en eje, 1 en punta
        vec3 col = barCol;

        // Oscurecimiento suave en modo claro para dar riqueza tipo gema; brillo en oscuro
        vec3 baseTint = mix(barCol * 0.78, barCol * 0.55, isDark);
        col = mix(baseTint, barCol, smoothstep(0.0, 0.45, vy));

        // Filamento central vertical de cristal (efecto cilindro luminoso)
        float dxNorm = abs(px.x - barCx) / max(barW * 0.5, 0.5);
        float coreFilament = (1.0 - smoothstep(0.0, 0.58, dxNorm)) * (0.20 + vy * 0.24);
        col = mix(col, vec3(1.0), coreFilament * mix(0.55, 0.85, isDark));

        // Punta luminosa cristalina en el extremo superior de la barra
        float tipDist = max(0.0, px.y - barTop);
        float tipGlow = exp(-tipDist / max(3.5, barW * 1.15)) * (0.55 + snarePulse * 0.30);
        col = mix(col, vec3(1.0), clamp(tipGlow * mix(0.55, 0.92, isDark), 0.0, 0.92));

        acc = blendOver(vec4(col * barMask, barMask), acc);
      }

      // Micro-destello de pico integrado (solo aparece cerca al caer un golpe)
      float peakGap = peakLevel - level;
      if (peakGap > 0.025 && peakGap < 0.28 && peakLevel > 0.16) {
        float peakH = peakLevel * maxUp * wing;
        float peakY = axisY - peakH - 3.5;
        float dDot = sdRoundedBox(
          px - vec2(barCx, peakY),
          vec2(barW * 0.42, 1.15),
          1.0
        );
        float fade = (1.0 - smoothstep(0.08, 0.28, peakGap)) * smoothstep(0.025, 0.055, peakGap);
        float dotMask = (1.0 - smoothstep(-0.6, 0.6, dDot)) * fade * mix(0.75, 0.90, isDark);
        if (dotMask > 0.002) {
          vec3 dotCol = mix(barCol, vec3(1.0), isDark * 0.72);
          acc = blendOver(vec4(dotCol * dotMask, dotMask), acc);
        }
      }
    } else {
      // ── 3B. Reflejo difuminado tipo espejo cristalino debajo del eje ──────
      float dy = px.y - axisY;
      float reflH = min(maxDown, barH * 0.58);

      if (dy <= reflH + 14.0) {
        // Suavizado progresivo (desenfoque óptico creciente con la distancia al espejo)
        float progress = clamp(dy / max(maxDown, 1.0), 0.0, 1.0);
        float blurEdge = 0.75 + progress * 4.2;
        float reflW = barW * (1.0 + progress * 0.28);
        float reflCorner = reflW * 0.5;

        vec2 rCenter = vec2(barCx, axisY + (reflH - reflCorner) * 0.5);
        vec2 rHalf = vec2(reflW * 0.5, (reflH + reflCorner) * 0.5);
        float dRefl = sdRoundedBox(px - rCenter, rHalf, reflCorner);

        float rMask = 1.0 - smoothstep(-blurEdge, blurEdge, dRefl);
        // Desvanecimiento exponencial suave hacia la zona limpia de la letra
        float vFade = exp(-dy / max(maxDown * 0.46, 1.0)) *
                      (1.0 - smoothstep(maxDown * 0.78, maxDown, dy));
        float rAlpha = rMask * vFade * mix(0.34, 0.48, isDark);

        if (rAlpha > 0.002) {
          // Tinte ligeramente más frío/suave en el reflejo para efecto cristal real
          vec3 rCol = mix(barCol, mix(barCol, vec3(1.0), 0.25), (1.0 - progress) * 0.25);
          acc = blendOver(vec4(rCol * rAlpha, rAlpha), acc);
        }
      }
    }
  }

  // ── 3-post. Destello óptico en la punta de cada barra activa (con vecinas) ─
  if (px.y <= axisY + 1.0) {
    for (int k = -1; k <= 1; k++) {
      float j = haloIdx0 + float(k);
      if (j < 0.0 || j >= COUNT) continue;
      int bandJ = (j < 32.0) ? int(31.0 - j) : int(j - 32.0);
      float dJ = float(bandJ) / 31.0;
      float levelJ = clamp(getBar(bandJ), 0.02, 1.0);
      if (levelJ <= 0.14) continue;
      float wingJ = 0.82 + 0.18 * (1.0 - dJ * dJ);
      float topJ = axisY - max(5.0, levelJ * maxUp * wingJ);
      float cxJ = marginX + (j + 0.5) * stepW;
      float dTip = length(px - vec2(cxJ, topJ + corner * 0.6));
      float tipFlare = exp(-dTip / (4.5 + levelJ * 5.0)) *
                       (0.22 + levelJ * 0.32 + snarePulse * 0.18) *
                       mix(0.28, 0.85, isDark);
      if (tipFlare > 0.002) {
        vec3 flareCol = mix(sampleCrystalPalette(dJ), vec3(1.0), 0.55);
        acc = blendOver(vec4(flareCol * tipFlare, tipFlare), acc);
      }
    }
  }

  // ── 4. Eje horizontal cristalino central (superficie del espejo) ───────────
  {
    float dAxis = abs(px.y - axisY);
    float coreLine = (1.0 - smoothstep(0.0, 1.15, dAxis)) * edgeFade;
    float glowLine = exp(-dAxis / (3.2 + bassPulse * 4.5)) * edgeFade;

    float centerBoost = 0.45 + 0.55 * (1.0 - distCenter);
    vec3 axisCol = mix(sampleCrystalPalette(distCenter), vec3(1.0), mix(0.25, 0.65, isDark));

    float aGlow = glowLine * (0.14 + bassPulse * 0.22) * centerBoost * mix(0.45, 1.0, isDark);
    if (aGlow > 0.002) {
      acc = blendOver(vec4(axisCol * aGlow, aGlow), acc);
    }

    float aCore = coreLine * (0.42 + bassPulse * 0.35) * centerBoost * mix(0.75, 0.95, isDark);
    if (aCore > 0.002) {
      acc = blendOver(vec4(axisCol * aCore, aCore), acc);
    }
  }

  fragColor = clamp(acc, 0.0, 1.0);
}
