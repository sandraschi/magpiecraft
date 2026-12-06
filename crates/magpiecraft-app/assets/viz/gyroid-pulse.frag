float gyroid(vec3 p) {
  return dot(sin(p), cos(p.yzx));
}
float map(vec3 p) {
  float g = gyroid(p * (1.2 + u_bass * 0.8));
  return length(p) - 1.2 - g * (0.35 + u_beat * 0.25) - u_bass * 0.4;
}
vec3 calcNormal(vec3 p) {
  vec2 e = vec2(0.001, 0.0);
  return normalize(vec3(
    map(p + e.xyy) - map(p - e.xyy),
    map(p + e.yxy) - map(p - e.yxy),
    map(p + e.yyx) - map(p - e.yyx)
  ));
}
void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * u_resolution) / min(u_resolution.x, u_resolution.y);
  vec3 ro = vec3(0.0, 0.0, -3.5);
  vec3 rd = normalize(vec3(uv, 1.2));
  float t = 0.0;
  vec3 col = vec3(0.02, 0.01, 0.05);
  for (int i = 0; i < 80; i++) {
    vec3 p = ro + rd * t;
    p.xy *= mat2(cos(u_time * 0.15), -sin(u_time * 0.15), sin(u_time * 0.15), cos(u_time * 0.15));
    float d = map(p);
    if (d < 0.001) {
      vec3 n = calcNormal(p);
      vec3 light = normalize(vec3(0.6, 0.8, -0.5));
      float diff = max(dot(n, light), 0.0);
      col = mix(vec3(0.1, 0.3, 0.9), vec3(0.9, 0.2, 0.6), u_mid) * (diff + 0.15);
      col += vec3(0.4, 0.1, 0.5) * pow(max(dot(reflect(rd, n), light), 0.0), 8.0);
      col *= 1.0 + u_beat * 0.6;
      break;
    }
    t += d;
    if (t > 20.0) break;
  }
  col += vec3(0.05, 0.02, 0.12) * u_high;
  fragColor = vec4(pow(col, vec3(0.9)), 1.0);
}