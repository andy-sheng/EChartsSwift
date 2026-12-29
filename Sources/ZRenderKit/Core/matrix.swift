// Ported from zrender/src/core/matrix.ts — keep in sync with upstream

import Foundation

/**
 * 3x2矩阵操作类
 * @exports zrender/tool/matrix
 */

/* global Float32Array */

// upstream: import {VectorArray} from './vector'  (VectorArray = SIMD2<Double>)

public typealias MatrixArray = [Double]

public enum matrix {

    /**
     * Create a identity matrix.
     */
    public static func create() -> MatrixArray {
        return [1, 0, 0, 1, 0, 0]
    }

    /**
     * 设置矩阵为单位矩阵
     */
    // out-param dropped, value-returning per CONVENTIONS §3
    // upstream: export function identity(out: MatrixArray): MatrixArray
    public static func identity() -> MatrixArray {
        return [1, 0, 0, 1, 0, 0]
    }

    /**
     * 复制矩阵
     */
    // out-param dropped, value-returning per CONVENTIONS §3
    // upstream: export function copy(out: MatrixArray, m: MatrixArray): MatrixArray
    public static func copy(_ m: MatrixArray) -> MatrixArray {
        return m    // an array is a value in Swift
    }

    /**
     * 矩阵相乘
     */
    // out-param dropped, value-returning per CONVENTIONS §3
    // upstream: export function mul(out: MatrixArray, m1: MatrixArray, m2: MatrixArray): MatrixArray
    public static func mul(_ m1: MatrixArray, _ m2: MatrixArray) -> MatrixArray {
        // Consider matrix.mul(m, m2, m);
        // where out is the same as m2.
        // So use temp constiable to escape error.
        let out0 = m1[0] * m2[0] + m1[2] * m2[1]
        let out1 = m1[1] * m2[0] + m1[3] * m2[1]
        let out2 = m1[0] * m2[2] + m1[2] * m2[3]
        let out3 = m1[1] * m2[2] + m1[3] * m2[3]
        let out4 = m1[0] * m2[4] + m1[2] * m2[5] + m1[4]
        let out5 = m1[1] * m2[4] + m1[3] * m2[5] + m1[5]
        return [out0, out1, out2, out3, out4, out5]
    }

    /**
     * 平移变换
     */
    // out-param dropped, value-returning per CONVENTIONS §3
    // upstream: export function translate(out: MatrixArray, a: MatrixArray, v: VectorArray): MatrixArray
    public static func translate(_ a: MatrixArray, _ v: VectorArray) -> MatrixArray {
        return [a[0], a[1], a[2], a[3], a[4] + v[0], a[5] + v[1]]
    }

    /**
     * Suppose positive y is towards screen-bottom and positive x is towards screen-right;
     * positive rotation means rotating anticlockwise. (opposite to CSS transform rotate)
     */
    // out-param dropped, value-returning per CONVENTIONS §3
    // upstream: export function rotate(out, a, rad, pivot = [0, 0]): MatrixArray
    public static func rotate(
        _ a: MatrixArray,
        _ rad: Double,
        _ pivot: VectorArray = VectorArray(0, 0)
    ) -> MatrixArray {
        let aa = a[0]
        let ac = a[2]
        let atx = a[4]
        let ab = a[1]
        let ad = a[3]
        let aty = a[5]
        let st = sin(rad)
        let ct = cos(rad)

        return [
            aa * ct + ab * st,
            -aa * st + ab * ct,
            ac * ct + ad * st,
            -ac * st + ct * ad,
            ct * (atx - pivot[0]) + st * (aty - pivot[1]) + pivot[0],
            ct * (aty - pivot[1]) - st * (atx - pivot[0]) + pivot[1]
        ]
    }

    /**
     * 缩放变换
     */
    // out-param dropped, value-returning per CONVENTIONS §3
    // upstream: export function scale(out: MatrixArray, a: MatrixArray, v: VectorArray): MatrixArray
    public static func scale(_ a: MatrixArray, _ v: VectorArray) -> MatrixArray {
        let vx = v[0]
        let vy = v[1]
        return [a[0] * vx, a[1] * vy, a[2] * vx, a[3] * vy, a[4] * vx, a[5] * vy]
    }

    /**
     * 求逆矩阵
     */
    // out-param dropped, value-returning per CONVENTIONS §3
    // upstream: export function invert(out: MatrixArray, a: MatrixArray): MatrixArray | null
    public static func invert(_ a: MatrixArray) -> MatrixArray? {

        let aa = a[0]
        let ac = a[2]
        let atx = a[4]
        let ab = a[1]
        let ad = a[3]
        let aty = a[5]

        var det = aa * ad - ab * ac
        if det == 0 || det.isNaN {   // upstream: if (!det) — JS falsy covers 0 and NaN
            return nil
        }
        det = 1.0 / det

        return [
            ad * det,
            -ab * det,
            -ac * det,
            aa * det,
            (ac * aty - ad * atx) * det,
            (ab * atx - aa * aty) * det
        ]
    }

    /**
     * Clone a new matrix.
     */
    public static func clone(_ a: MatrixArray) -> MatrixArray {
        return copy(a)
    }
}
