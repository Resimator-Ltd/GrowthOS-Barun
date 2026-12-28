// One visitor with bad intentions: thousands of connections from one address, each with the beginning
// of a request that never ends. A connection that is closed is opened again. When it is stopped, it says
// the most of them that it held at one time, each for more than a second.
import { connect } from 'node:net';

const [from, http, https] = process.argv.slice(2);
const EACH = 3000;

const beginnings = new Map([
  [http, 'GET / HTTP/1.1\r\nHost: localhost\r\nX: '],
  // The first bytes of an encrypted greeting that says it is 512 bytes long.
  [https, Buffer.from([0x16, 0x03, 0x01, 0x02, 0x00, 0x01])],
]);

const held = new Map();

function crowd(port, beginning) {
  const socket = connect({ host: '127.0.0.1', port: Number(port), localAddress: from });
  socket.on('connect', () => {
    held.set(socket, Date.now());
    socket.write(beginning);
  });
  socket.on('error', () => {});
  socket.on('close', () => {
    held.delete(socket);
    setTimeout(crowd, 1000, port, beginning);
  });
}

for (const [port, beginning] of beginnings) {
  // A few at a time, or this program has enough to do with itself.
  for (let one = 0; one < EACH; one += 1) setTimeout(crowd, one, port, beginning);
}

let most = 0;
setInterval(() => {
  const long = [...held.values()].filter((since) => Date.now() - since > 1000);
  most = Math.max(most, long.length);
}, 500);

function stop() {
  console.log(most);
  process.exit();
}
process.on('SIGTERM', stop);
// Also when nobody is left to stop it, or it would crowd the door of the next rehearsal.
setTimeout(stop, 60_000);
