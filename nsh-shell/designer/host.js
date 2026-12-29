// What the designer asks of the browser page it runs in: a folder of the
// visitor's files, a file to save, and where the page is.

const MAX_FILES = 64;
const MAX_FILE = 16 * 1024 * 1024;

function base64(bytes) {
  let text = '';
  for (let at = 0; at < bytes.length; at += 0x8000) {
    text += String.fromCharCode.apply(null, bytes.subarray(at, at + 0x8000));
  }
  return btoa(text);
}

// The files of a folder the visitor picks, without those in folders inside
// it; an empty list when they cancel.
function folder() {
  return new Promise(resolve => {
    const input = document.createElement('input');
    input.type = 'file';
    input.webkitdirectory = true;
    // Some browsers open the picker only for an input that is in the page.
    input.hidden = true;
    document.body.append(input);
    input.addEventListener('cancel', () => {
      input.remove();
      resolve([]);
    });
    input.addEventListener('change', async () => {
      input.remove();
      const picked = [...(input.files ?? [])]
        .filter(file => file.webkitRelativePath.split('/').length <= 2)
        .filter(file => file.size <= MAX_FILE)
        .slice(0, MAX_FILES);
      const files = [];
      for (const file of picked) {
        const bytes = new Uint8Array(await file.arrayBuffer());
        files.push({name: file.name, base64: base64(bytes)});
      }
      resolve(files);
    });
    input.click();
  });
}

function save({name, text}) {
  const address = URL.createObjectURL(
    new Blob([String(text)], {type: 'application/json'}),
  );
  const link = document.createElement('a');
  link.href = address;
  link.download = String(name).replace(/[^\w.-]/g, '_') || 'skin.jsonc';
  link.click();
  setTimeout(() => URL.revokeObjectURL(address), 1000);
  return true;
}

const functions = new Map([
  ['page.folder', folder],
  ['page.save', save],
  // Where the page is: its query, and the built-in skins' folder beside it.
  [
    'page.address',
    () => ({
      query: location.search,
      skins: new URL('skins/', location.href).href,
    }),
  ],
]);

export async function createHost() {
  return {
    call(name, args) {
      const f = functions.get(name);
      if (!f) throw new Error(`no host function ${name}`);
      return f(args);
    },
  };
}
