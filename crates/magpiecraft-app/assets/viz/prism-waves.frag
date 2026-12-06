void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * u_resolution) / min(u_resolution.x, u_resolution.y);
  float t = u_time * (0.55 + u_bpm / 280.0);
  float w = 0.0;
  for (float i = 1.0; i <= 5.0; i++) {
    w += sin(i * dot(uv, vec2(1.2, 0.9)) + t * i * 0.35 + u_bass * 2.5) / i;
  }
  float caustic = pow(abs(sin(w * 6.0 + u_mid * 3.0)), 1.8);
  vec3 col = 0.5 + 0.5 * cos(vec3(0.0, 2.2, 4.4) + w * 2.5 + t);
  col *= 0.25 + caustic * (1.2 + u_beat * 0.7);
  col += vec3(1.0) * caustic * caustic * u_high * 0.4;
  fragColor = vec4(pow(col, vec3(0.95)), 1.0);
}