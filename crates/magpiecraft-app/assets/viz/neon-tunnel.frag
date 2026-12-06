void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * u_resolution) / min(u_resolution.x, u_resolution.y);
  float speed = 1.5 + u_bpm / 120.0 + u_bass * 2.0;
  float z = 1.0 / (abs(uv.y) + 0.08);
  float x = uv.x * z;
  float t = u_time * speed;
  float grid = abs(sin(x * 3.0 + t)) * abs(sin(z * 0.5 - t * 1.3));
  grid = pow(grid, 0.35 + u_mid * 0.3);
  vec3 col = mix(vec3(0.0, 0.15, 0.25), vec3(0.6, 0.1, 0.9), grid);
  col += vec3(0.2, 0.8, 1.0) * pow(grid, 3.0) * (0.5 + u_beat);
  col *= 0.6 + 0.4 * smoothstep(0.0, 1.5, z * 0.08);
  fragColor = vec4(col, 1.0);
}