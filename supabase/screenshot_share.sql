-- Ekran görüntüsü paylaşım bağlantıları (West Client 0.6.24)
-- Görüntüler herkese açık "media" deposunda, kullanıcının kendi klasöründe (<uid>/shots/…) durur.
-- social.sql daha önce çalıştırıldıysa depo zaten vardır; bu dosya tekrar çalıştırılabilir.

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('media', 'media', true, 8388608, array['image/png', 'image/jpeg', 'image/webp', 'image/gif'])
on conflict (id) do update set public = true, file_size_limit = 8388608, allowed_mime_types = excluded.allowed_mime_types;

drop policy if exists "media: herkes görür" on storage.objects;
create policy "media: herkes görür" on storage.objects for select using (bucket_id = 'media');
drop policy if exists "media: kendi klasörüne yükle" on storage.objects;
create policy "media: kendi klasörüne yükle" on storage.objects for insert to authenticated
  with check (bucket_id = 'media' and (storage.foldername(name))[1] = auth.uid()::text);
drop policy if exists "media: kendi dosyasını sil" on storage.objects;
create policy "media: kendi dosyasını sil" on storage.objects for delete to authenticated
  using (bucket_id = 'media' and (storage.foldername(name))[1] = auth.uid()::text);
