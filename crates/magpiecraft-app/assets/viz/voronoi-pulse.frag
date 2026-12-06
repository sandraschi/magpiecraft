vec2 hash2(vec2 p) {
  p = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
  return fract(sin(p) * 43758.5453);
}
void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution;
  vec2 g = uv * (5.0 + u_bass * 2.0);
  vec2 id = floor(g);
  vec2 f = fract(g);
  float t = u_time * (0.4 + u_bpm / 320.0);
  float md = 1e3;
  vec2 mg;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 o = vec2(float(x), float(y));
      vec2 h = hash2(id + o);
      h = 0.5 + 0.5 * sin(t + 6.28 * h);
      vec2 r = o + h - f;
      float d = dot(r, r);
      if (d < md) {
        md = d;
        mg = r;
      }
    }
  }
  float edge = smoothstep(0.02, 0.0, sqrt(md) - (0.35 - u_beat * 0.08));
  vec3 fill = 0.55 + 0.45 * cos(vec3(0.0, 2.0, 4.0) + md * 12.0 + u_mid * 4.0);
  vec3 col = vec3(0.03, 0.04, 0.07);
  col = mix(col, fill, 1.0 - edge);
  col += vec3(0.7, 0.95, 1.0) * edge * (0.35 + u_beat * 0.65);
  fragColor = vec4(col, 1.0);
}