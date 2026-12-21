const database = () => new Promise((resolve, reject) => {
  const request = indexedDB.open('pixel-motion-studio', 1);
  request.onupgradeneeded = () => request.result.createObjectStore('projects');
  request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error);
});
async function access(mode, operation) {
  const db = await database();
  return new Promise((resolve, reject) => {
    const transaction = db.transaction('projects', mode), request = operation(transaction.objectStore('projects'));
    transaction.oncomplete = () => { db.close(); resolve(request.result); };
    transaction.onerror = transaction.onabort = () => { db.close(); reject(transaction.error || new Error('저장하지 못했습니다.')); };
  });
}
export const loadProject = () => access('readonly', (store) => store.get('working'));
export const saveProject = (text) => access('readwrite', (store) => store.put(text, 'working'));
