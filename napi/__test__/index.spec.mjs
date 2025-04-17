import test from 'ava'
import { scan } from '../index.js'

// Define interval frequency for checking event loop responsiveness
const EVENT_LOOP_CHECK_INTERVAL_MS = 1;

/**
 * Helper function to assert that an async operation allows the event loop to run.
 * It checks if a counter, incremented by a setInterval, increases during the operation.
 * @param {object} t - AVA test object.
 * @template T
 * @param {() => Promise<T>} asyncOperation - The async function to execute and test.
 * @param {string} operationName - A descriptive name for the operation for error messages.
 * @param {{ value: number }} counterRef - An object holding the counter value, passed by reference.
 * @returns {Promise<any>} The result of the asyncOperation. JSDoc inference for T isn't reliable here.
 */
async function assertRun(t, asyncOperation, operationName, counterRef) {
  const counterBefore = counterRef.value;
  await new Promise(resolve => setTimeout(resolve, EVENT_LOOP_CHECK_INTERVAL_MS * 2));
  const result = await asyncOperation(); // Execute the operation
  const counterAfter = counterRef.value;
  t.true(
    counterAfter > counterBefore,
    `Event loop counter should increment during ${operationName},. Before: ${counterBefore}, After: ${counterAfter}`
  );
  return result;
}


test('scan and llmText should run asynchronously without blocking the event loop', async (t) => {
  // Consider using a smaller, controlled directory for faster tests if possible
  const inputPath = "/home/user/projs/dumpfs";

  // Use an object to pass the counter by reference to the helper function
  const counterRef = { value: 0 };
  const intervalId = setInterval(() => {
    counterRef.value++;
  }, EVENT_LOOP_CHECK_INTERVAL_MS);

  try {
    /** @type {import('../index.js').DumpfsScanData} */
    const output = await assertRun( t, () => scan(inputPath, undefined), 'scan', counterRef);

    t.truthy(output, 'Scan should return an output object');
    t.is(typeof output.llmText, 'function', 'Output object should have an llmText method');

    /** @type {string} */
    const result = await assertRun( t, () => output.llmText(), 'llmText', counterRef);
    t.is(typeof result, 'string', 'llmText should return a string'); // Runtime type check

    t.pass('Asynchronous operations completed and allowed the event loop to run.');
  } finally {
    clearInterval(intervalId);
  }
});
