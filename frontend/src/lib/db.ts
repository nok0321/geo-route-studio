import Dexie, { type Table } from 'dexie';

export interface CachedRoute {
  id: string;
  name: string;
  data: string; // JSON serialized route detail
  updatedAt: number; // timestamp
}

export interface PendingOperation {
  id?: number;
  type: 'create' | 'update' | 'delete';
  routeId: string;
  payload: string; // JSON
  createdAt: number;
}

export class GeoRouteDb extends Dexie {
  routes!: Table<CachedRoute, string>;
  pendingOps!: Table<PendingOperation, number>;

  constructor() {
    super('GeoRouteStudio');
    this.version(1).stores({
      routes: 'id, name, updatedAt',
      pendingOps: '++id, type, routeId, createdAt',
    });
  }
}

export const db = new GeoRouteDb();
