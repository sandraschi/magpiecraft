float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = hash(i);
  float b = hash(i + vec2(1.0, 0.0));
  float c = hash(i + vec2(0.0, 1.0));
  float d = hash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
float fbm(vec2 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 5; i++) {
    v += a * noise(p);
    p *= 2.1;
    a *= 0.5;
  }
  return v;
}
void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution;
  vec2 p = uv * 3.0 + vec2(u_time * 0.03, u_time * 0.02);
  float n = fbm(p + u_bass);
  float n2 = fbm(p * 2.0 - u_time * 0.05);
  vec3 col = mix(vec3(0.05, 0.02, 0.15), vec3(0.8, 0.1, 0.5), n);
  col = mix(col, vec3(0.2, 0.5, 1.0), n2 * 0.6);
  col += vec3(1.0) * pow(n2, 8.0) * u_high * 2.0;
  col *= 0.8 + u_beat * 0.4;
  fragColor = vec4(col, 1.0);
}