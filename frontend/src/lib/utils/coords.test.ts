import { describe, it, expect } from 'vitest';
import { toLatlng, toApiCoord } from './coords';

describe('toLatlng', () => {
  it('バックエンドの [lon, lat] を Leaflet の [lat, lng] に変換する', () => {
    // バックエンド/GeoJSON: [longitude, latitude]
    const result = toLatlng([139.77, 35.68]);
    expect(result).toEqual([35.68, 139.77]);
  });

  it('負値の経度・緯度でも変換が正しい（西半球・南半球）', () => {
    // ニューヨーク: lon=-74.00, lat=40.71
    const result = toLatlng([-74.00, 40.71]);
    expect(result).toEqual([40.71, -74.00]);
  });

  it('東経 0° / 赤道でも変換が正しい', () => {
    const result = toLatlng([0.0, 0.0]);
    expect(result).toEqual([0.0, 0.0]);
  });
});

describe('toApiCoord', () => {
  it('latitude/longitude フィールドをそのまま返す', () => {
    const result = toApiCoord({ latitude: 35.68, longitude: 139.77 });
    expect(result).toEqual({ latitude: 35.68, longitude: 139.77 });
  });

  it('負値の座標でもフィールドが保持される', () => {
    const result = toApiCoord({ latitude: -33.87, longitude: 151.21 });
    expect(result.latitude).toBe(-33.87);
    expect(result.longitude).toBe(151.21);
  });
});
