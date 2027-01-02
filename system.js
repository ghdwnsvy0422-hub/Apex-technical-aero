const none = () => 0;
export const fd_write = none;
export const fd_close = none;
export const fd_seek = none;
export const fd_fdstat_get = none;
export const environ_get = none;
export const environ_sizes_get = none;
export const proc_exit = () => {
  throw new Error("the program stopped");
};
