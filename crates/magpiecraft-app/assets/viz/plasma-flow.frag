void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution;
  vec2 p = uv * 4.0;
  float t = u_time * (0.4 + u_bpm / 300.0);
  float v = 0.0;
  v += sin(p.x + t);
  v += sin(p.y + t * 1.2);
  v += sin(p.x + p.y + t * 0.8);
  v += sin(length(p - 2.0) + t * 1.5);
  v += u_bass * 2.0;
  vec3 col = 0.5 + 0.5 * cos(vec3(0.0, 2.0, 4.0) + v * 2.0 + u_mid * 3.0);
  col *= 0.7 + u_beat * 0.5;
  fragColor = vec4(col, 1.0);
}