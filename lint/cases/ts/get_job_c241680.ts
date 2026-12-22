export async function getJob(req: (path: string) => Promise<unknown>, id: string): Promise<unknown> {
  try {
    return await req(`/api/jobs/${id}`);
  } catch {
    return undefined;
  }
}
