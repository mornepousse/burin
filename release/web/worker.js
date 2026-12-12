// The page's worker: Burin a second time, given the program the page compiled, working out the
// toolpaths the page hands it (Burin's work_order) while the page goes on answering.
let ready = null;
let workOrder = null;

onmessage = async (event) => {
  const data = event.data;
  if (data.module) {
    ready = import(data.glue).then(async (glue) => {
      await glue.default({ module_or_path: data.module });
      workOrder = glue.work_order;
    });
    return;
  }
  try {
    await ready;
    const result = workOrder(data.order);
    postMessage(result, [result.buffer]);
  } catch (e) {
    // The page takes an empty answer for "work it out yourself": its own number is missing.
    postMessage(new Uint8Array(0));
  }
};
