export async function settle(added: string[]): Promise<string[]> {
  await new Promise((r) => setTimeout(r, 50));
  return added;
}
