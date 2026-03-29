/** オンライン/オフライン状態管理 */
let isOnline = $state(typeof navigator !== 'undefined' ? navigator.onLine : true);
let pendingCount = $state(0);

export function getIsOnline(): boolean {
  return isOnline;
}

export function getPendingCount(): number {
  return pendingCount;
}

export function setPendingCount(count: number) {
  pendingCount = count;
}

/** ブラウザのオンライン/オフラインイベントを監視 */
export function initOnlineListener() {
  if (typeof window === 'undefined') return;

  window.addEventListener('online', () => {
    isOnline = true;
  });
  window.addEventListener('offline', () => {
    isOnline = false;
  });
}
