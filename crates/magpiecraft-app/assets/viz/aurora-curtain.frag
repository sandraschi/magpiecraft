float wave(vec2 p, float t) {
  return sin(p.x * 3.0 + t) * 0.5 + sin(p.x * 7.0 - t * 1.3) * 0.25;
}
void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution;
  vec2 p = (uv - 0.5) * vec2(u_resolution.x / u_resolution.y, 1.0);
  float t = u_time * (0.25 + u_bpm / 500.0);
  float curtain = 0.0;
  for (float i = 0.0; i < 4.0; i++) {
    float layer = wave(p * (1.2 + i * 0.15) + vec2(i * 0.4, u_bass * 0.3), t * (1.0 + i * 0.12));
    float band = smoothstep(0.15 + i * 0.05, 0.45 + i * 0.08, uv.y + layer * 0.12);
    band *= smoothstep(1.0, 0.55 + i * 0.08, uv.y);
    curtain += band * (0.35 + u_mid * 0.4);
  }
  vec3 green = vec3(0.1, 0.95, 0.55);
  vec3 violet = vec3(0.55, 0.25, 1.0);
  vec3 col = mix(vec3(0.02, 0.04, 0.08), mix(green, violet, uv.x + sin(t) * 0.2), curtain);
  col += vec3(0.9, 1.0, 1.0) * u_high * curtain * 0.35;
  col *= 0.85 + u_beat * 0.35;
  fragColor = vec4(col, 1.0);
}