void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * u_resolution) / min(u_resolution.x, u_resolution.y);
  float horizon = 0.15 + u_mid * 0.1;
  float persp = 1.0 / max(uv.y + horizon, 0.001);
  vec2 grid = vec2(uv.x * persp, persp + u_time * (0.8 + u_bpm / 200.0));
  vec2 g = abs(fract(grid * vec2(8.0, 4.0)) - 0.5);
  float line = smoothstep(0.02, 0.0, min(g.x, g.y));
  vec3 sky = mix(vec3(0.05, 0.0, 0.12), vec3(0.2, 0.0, 0.35), uv.y + 0.5);
  vec3 col = sky;
  col += vec3(1.0, 0.2, 0.8) * line * (0.5 + u_beat);
  col += vec3(0.1, 0.6, 1.0) * line * line * 2.0;
  col *= 1.0 + u_bass * 0.3;
  fragColor = vec4(col, 1.0);
}