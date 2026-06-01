export default async function handle() {
    ai00.call("core.print", "Hello from QuickJS!");
    const osInfo = ai00.call("os.info", "");
    const version = ai00.call("core.version", "");
    return {
        message: "Hello from JS plugin!",
        version: version,
        os: osInfo,
        args: __args,
    };
}
