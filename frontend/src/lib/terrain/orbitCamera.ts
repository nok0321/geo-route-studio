/** 球面座標系のオービットカメラ */
export class OrbitCamera {
  theta: number;   // azimuth angle (radians)
  phi: number;     // polar angle (radians)
  radius: number;  // distance from target
  target: [number, number, number];

  constructor() {
    this.theta = Math.PI / 4;
    this.phi = Math.PI / 3;
    this.radius = 3.0;
    this.target = [0, 0, 0];
  }

  /** カメラ位置を取得 */
  getEye(): [number, number, number] {
    const x = this.target[0] + this.radius * Math.sin(this.phi) * Math.cos(this.theta);
    const y = this.target[1] + this.radius * Math.cos(this.phi);
    const z = this.target[2] + this.radius * Math.sin(this.phi) * Math.sin(this.theta);
    return [x, y, z];
  }

  /** ビュー行列を返す (Float32Array, column-major) */
  getViewMatrix(): Float32Array {
    const eye = this.getEye();
    return lookAt(eye, this.target, [0, 1, 0]);
  }

  rotate(dTheta: number, dPhi: number) {
    this.theta += dTheta;
    this.phi = Math.max(0.1, Math.min(Math.PI - 0.1, this.phi - dPhi));
  }

  zoom(delta: number) {
    this.radius = Math.max(0.5, Math.min(10.0, this.radius + delta));
  }
}

/** 透視投影行列 */
export function perspective(fov: number, aspect: number, near: number, far: number): Float32Array {
  const f = 1.0 / Math.tan(fov / 2);
  const nf = 1 / (near - far);
  return new Float32Array([
    f / aspect, 0, 0, 0,
    0, f, 0, 0,
    0, 0, (far + near) * nf, -1,
    0, 0, 2 * far * near * nf, 0,
  ]);
}

/** lookAt 行列 */
function lookAt(eye: [number, number, number], target: [number, number, number], up: [number, number, number]): Float32Array {
  const zx = eye[0] - target[0], zy = eye[1] - target[1], zz = eye[2] - target[2];
  let len = Math.sqrt(zx * zx + zy * zy + zz * zz);
  const z0 = zx / len, z1 = zy / len, z2 = zz / len;

  const x0 = up[1] * z2 - up[2] * z1;
  const x1 = up[2] * z0 - up[0] * z2;
  const x2 = up[0] * z1 - up[1] * z0;
  len = Math.sqrt(x0 * x0 + x1 * x1 + x2 * x2);
  const xn0 = x0 / len, xn1 = x1 / len, xn2 = x2 / len;

  const y0 = z1 * xn2 - z2 * xn1;
  const y1 = z2 * xn0 - z0 * xn2;
  const y2 = z0 * xn1 - z1 * xn0;

  return new Float32Array([
    xn0, y0, z0, 0,
    xn1, y1, z1, 0,
    xn2, y2, z2, 0,
    -(xn0 * eye[0] + xn1 * eye[1] + xn2 * eye[2]),
    -(y0 * eye[0] + y1 * eye[1] + y2 * eye[2]),
    -(z0 * eye[0] + z1 * eye[1] + z2 * eye[2]),
    1,
  ]);
}

/** 4x4行列の乗算 */
export function multiplyMat4(a: Float32Array, b: Float32Array): Float32Array {
  const out = new Float32Array(16);
  for (let i = 0; i < 4; i++) {
    for (let j = 0; j < 4; j++) {
      out[j * 4 + i] = a[i] * b[j * 4] + a[4 + i] * b[j * 4 + 1] + a[8 + i] * b[j * 4 + 2] + a[12 + i] * b[j * 4 + 3];
    }
  }
  return out;
}
