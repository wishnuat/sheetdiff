let n = 0;
export async function open() {
  n += 1;
  return n % 2 ? "C:\\Users\\alex\\Documents\\Catalogue October.xlsx" : "C:\\Users\\alex\\Downloads\\Catalogue November (final).xlsx";
}
export async function save() {
  return "C:\\Users\\alex\\Downloads\\Catalogue November (final) - changes.xlsx";
}
