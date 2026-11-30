-- West Client · Bulut yedeği
-- Paketler (mod listesi, ayarlar, config dosyaları) ve dünyalar West hesabına yedeklenir;
-- başka bilgisayarda giriş yapınca geri yüklenir. Dosyalar yalnızca sahibinin görebildiği
-- "backups" deposunda <kullanıcı kimliği>/… altında durur.
-- Sınırlar: dosya başına 50 MB, hesap başına toplam 250 MB (ücretsiz Supabase planı 1 GB'tır).
-- Supabase → SQL Editor'de bir kez çalıştır.

insert into storage.buckets (id, name, public, file_size_limit)
values ('backups', 'backups', false, 52428800)
on conflict (id) do update set public = false, file_size_limit = 52428800;

drop policy if exists "backups okuma" on storage.objects;
create policy "backups okuma" on storage.objects for select to authenticated
  using (bucket_id = 'backups' and (storage.foldername(name))[1] = auth.uid()::text);
drop policy if exists "backups ekleme" on storage.objects;
create policy "backups ekleme" on storage.objects for insert to authenticated
  with check (bucket_id = 'backups' and (storage.foldername(name))[1] = auth.uid()::text);
drop policy if exists "backups güncelleme" on storage.objects;
create policy "backups güncelleme" on storage.objects for update to authenticated
  using (bucket_id = 'backups' and (storage.foldername(name))[1] = auth.uid()::text)
  with check (bucket_id = 'backups' and (storage.foldername(name))[1] = auth.uid()::text);
drop policy if exists "backups silme" on storage.objects;
create policy "backups silme" on storage.objects for delete to authenticated
  using (bucket_id = 'backups' and (storage.foldername(name))[1] = auth.uid()::text);

create table if not exists public.cloud_backups (
  id uuid primary key default gen_random_uuid(),
  owner uuid not null default auth.uid() references auth.users (id) on delete cascade,
  kind text not null check (kind in ('instance', 'world')),
  instance_key text not null check (char_length(instance_key) <= 128),
  instance_name text not null default '' check (char_length(instance_name) <= 64),
  world text check (world is null or char_length(world) <= 128),
  mc text not null default '' check (char_length(mc) <= 32),
  loader text not null default '' check (char_length(loader) <= 16),
  path text not null check (char_length(path) <= 300),
  size bigint not null default 0 check (size >= 0 and size <= 52428800),
  manifest jsonb check (manifest is null or pg_column_size(manifest) < 65536),
  updated_at timestamptz not null default now(),
  unique (owner, path)
);

alter table public.cloud_backups enable row level security;

drop policy if exists "cloud_backups sahibi" on public.cloud_backups;
create policy "cloud_backups sahibi" on public.cloud_backups for all to authenticated
  using (owner = auth.uid()) with check (owner = auth.uid());

-- Hesap başına toplam 250 MB
create or replace function public.cloud_backups_quota() returns trigger
language plpgsql security definer set search_path = public as $$
declare total bigint;
begin
  select coalesce(sum(size), 0) into total from public.cloud_backups
  where owner = new.owner and id <> new.id;
  if total + new.size > 262144000 then
    raise exception 'cloud backup quota exceeded';
  end if;
  return new;
end;
$$;

drop trigger if exists cloud_backups_quota on public.cloud_backups;
create trigger cloud_backups_quota before insert or update on public.cloud_backups
  for each row execute function public.cloud_backups_quota();
