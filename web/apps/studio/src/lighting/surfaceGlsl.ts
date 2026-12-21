/**
 * The GLSL `lighting/surfaceShader.ts` splices into three.js's standard and physical materials:
 * the surface detail (`SURF_DETAIL`: tri-planar relief bumping the normal and the clear coat,
 * roughness following its slow variation) and a robot's livery (`SURF_LIVERY`: end caps, the
 * rings round them, sleeve bands and the tool flange, found from the mesh's own position).
 */

/** The most end caps and bands one material carries. */
export const LIVERY_CAPS = 8;
export const LIVERY_BANDS = 4;

/** Declarations for the vertex shader (after `#include <common>`). */
export const VERTEX_HEADER = /* glsl */ `
varying vec3 vSurfPos;
varying vec3 vSurfNrm;`;

/** Declarations and helpers for the fragment shader (after `#include <common>`). */
export const FRAGMENT_HEADER = /* glsl */ `
varying vec3 vSurfPos;
varying vec3 vSurfNrm;
#ifdef SURF_DETAIL
uniform sampler2D surfMap;
uniform float surfTile;
uniform float surfBump;
uniform float surfRough;
vec2 surfDetail() {
  vec3 w = pow(abs(normalize(vSurfNrm)), vec3(4.0));
  w /= max(w.x + w.y + w.z, 1e-5);
  vec3 p = vSurfPos / surfTile;
  return texture2D(surfMap, p.yz).rg * w.x + texture2D(surfMap, p.zx).rg * w.y + texture2D(surfMap, p.xy).rg * w.z;
}
vec3 surfPerturb(vec3 pos, vec3 n, vec2 dh, float face) {
  vec3 sx = dFdx(pos);
  vec3 sy = dFdy(pos);
  vec3 r1 = cross(sy, n);
  vec3 r2 = cross(n, sx);
  float det = dot(sx, r1) * face;
  vec3 grad = sign(det) * (dh.x * r1 + dh.y * r2);
  return normalize(abs(det) * n - grad);
}
#endif
#ifdef SURF_LIVERY
uniform vec4 livCapA[${LIVERY_CAPS}];
uniform vec4 livCapB[${LIVERY_CAPS}];
uniform int livCaps;
uniform vec4 livBandA[${LIVERY_BANDS}];
uniform vec4 livBandB[${LIVERY_BANDS}];
uniform vec4 livBandC[${LIVERY_BANDS}];
uniform int livBands;
uniform vec4 livFlangeA;
uniform vec4 livFlangeB;
uniform vec3 livCapColor;
uniform vec3 livRingColor;
uniform vec3 livBandColor;
uniform vec3 livFlangeColor;
uniform vec4 livRough;
uniform float livRingWidth;
uniform float livRingDepth;
float livStep(float edge, float x) {
  float aa = max(fwidth(x), 1e-6);
  return smoothstep(edge - aa, edge + aa, x);
}
#endif`;

/** After `#include <color_fragment>`: the livery's regions, and their colours. */
export const LIVERY_COLOUR = /* glsl */ `
#ifdef SURF_LIVERY
float livCap = 0.0;
float livRing = 0.0;
float livBand = 0.0;
float livFlange = 0.0;
for (int i = 0; i < ${LIVERY_CAPS}; i++) {
  if (i >= livCaps) break;
  vec3 q = vSurfPos - livCapA[i].xyz;
  vec3 d = livCapB[i].xyz;
  float s = dot(q, d);
  float r = length(q - s * d);
  float depth = livCapA[i].w - s;
  float rc = livCapB[i].w;
  float inner = 1.0 - livStep(rc - livRingWidth, r);
  livCap = max(livCap, (1.0 - livStep(0.0025, depth)) * inner);
  livRing = max(livRing, (1.0 - livStep(livRingDepth, depth)) * (1.0 - inner) * (1.0 - livStep(rc + 0.004, r)));
}
for (int i = 0; i < ${LIVERY_BANDS}; i++) {
  if (i >= livBands) break;
  vec3 q = vSurfPos - livBandA[i].xyz;
  vec3 t = livBandB[i].xyz;
  float s = dot(q, t);
  float r = length(q - s * t);
  float s0 = livBandB[i].w;
  float s1 = livBandC[i].x;
  float w = livBandC[i].y;
  float low = livStep(s0, s) * (1.0 - livStep(s0 + w, s)) * mod(livBandC[i].z, 2.0);
  float high = livStep(s1 - w, s) * (1.0 - livStep(s1, s)) * step(1.5, livBandC[i].z);
  livBand = max(livBand, (1.0 - livStep(livBandA[i].w + 0.003, r)) * max(low, high));
}
if (livFlangeB.w > 0.0) {
  vec3 q = vSurfPos - livFlangeA.xyz;
  float s = dot(q, livFlangeB.xyz);
  float r = length(q - s * livFlangeB.xyz);
  livFlange = livStep(livFlangeA.w, s) * (1.0 - livStep(livFlangeB.w, r));
}
livCap *= (1.0 - livFlange) * (1.0 - livRing);
livRing *= 1.0 - livFlange;
livBand *= 1.0 - livFlange;
diffuseColor.rgb = mix(diffuseColor.rgb, livCapColor, livCap);
diffuseColor.rgb = mix(diffuseColor.rgb, livRingColor, livRing);
diffuseColor.rgb = mix(diffuseColor.rgb, livBandColor, livBand);
diffuseColor.rgb = mix(diffuseColor.rgb, livFlangeColor, livFlange);
#endif`;

/** After `#include <roughnessmap_fragment>`. */
export const ROUGHNESS = /* glsl */ `
#ifdef SURF_LIVERY
roughnessFactor = mix(roughnessFactor, livRough.x, livCap);
roughnessFactor = mix(roughnessFactor, livRough.y, livRing);
roughnessFactor = mix(roughnessFactor, livRough.z, livBand);
roughnessFactor = mix(roughnessFactor, livRough.w, livFlange);
#endif
#ifdef SURF_DETAIL
vec2 surfH = surfDetail();
roughnessFactor = clamp(roughnessFactor * (1.0 + surfRough * (2.0 * surfH.y - 1.0)), 0.03, 1.0);
#endif`;

/** After `#include <metalnessmap_fragment>`: the flange is bare metal. */
export const METALNESS = /* glsl */ `
#ifdef SURF_LIVERY
metalnessFactor = mix(metalnessFactor, 1.0, livFlange);
#endif`;

/** After `#include <normal_fragment_maps>`: the relief, softer on caps, rings and flange. */
export const NORMAL = /* glsl */ `
#ifdef SURF_DETAIL
float surfW = 1.0;
#ifdef SURF_LIVERY
surfW = 1.0 - 0.6 * max(livCap, livRing) - 0.4 * livFlange;
#endif
vec2 surfDh = vec2(dFdx(surfH.x), dFdy(surfH.x)) * surfBump * surfW;
normal = surfPerturb(-vViewPosition, normal, surfDh, faceDirection);
#endif`;

/** After `#include <clearcoat_normal_fragment_maps>`: the clear coat takes the relief too. */
export const CLEARCOAT_NORMAL = /* glsl */ `
#if defined(SURF_DETAIL) && defined(USE_CLEARCOAT)
clearcoatNormal = surfPerturb(-vViewPosition, clearcoatNormal, surfDh, faceDirection);
#endif`;

/** After `#include <lights_physical_fragment>`: only the painted body is clear-coated. */
export const CLEARCOAT = /* glsl */ `
#if defined(SURF_LIVERY) && defined(USE_CLEARCOAT)
material.clearcoat *= 1.0 - max(max(livCap, livRing), max(livBand, livFlange));
#endif`;
