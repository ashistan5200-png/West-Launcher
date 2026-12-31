-- West Client · Hata raporları
-- Kullanıcı Ayarlar → "Hata raporu gönder"i açtıysa hatanın türü ve yığın izi buraya yazılır. Oyuncu adı, hesap,
-- dosya yolu, dünya ve sunucu adı gönderilmez; IP adresi saklanmaz. Uygulama yalnızca yazabilir, okuyamaz.
-- Raporlar 90 gün sonra silinir. Supabase → SQL Editor'de bir kez çalıştır.
-- Okumak için: Table Editor → crash_summary (en sık görülen hatalar üstte).

create table if not exists public.crash_reports (
  id bigint generated always as identity primary key,
  created_at timestamptz not null default now(),
  kind text not null check (kind in ('game', 'ui', 'app')),
  title text not null check (char_length(title) between 1 and 300),
  stack text not null default '' check (char_length(stack) <= 4000),
  app text not null check (char_length(app) <= 20),
  os text not null check (char_length(os) <= 40),
  mc text check (mc is null or char_length(mc) <= 40),
  loader text check (loader is null or char_length(loader) <= 20)
);
create index if not exists crash_reports_created on public.crash_reports (created_at);

alter table public.crash_reports enable row level security;
-- Politika yok: anon/authenticated doğrudan okuyamaz, yazamaz.
revoke all on public.crash_reports from anon, authenticated;

create or replace function public.report_crash(p_report jsonb)
returns void
language plpgsql
security definer
set search_path = public
as $$
begin
  delete from public.crash_reports where created_at < now() - interval '90 days';
  -- Taşkına karşı: dakikada en fazla 120 rapor, fazlası sessizce atılır
  if (select count(*) from public.crash_reports where created_at > now() - interval '1 minute') >= 120 then
    return;
  end if;
  insert into public.crash_reports (kind, title, stack, app, os, mc, loader)
  values (p_report->>'kind', left(p_report->>'title', 300), left(coalesce(p_report->>'stack', ''), 4000),
          left(p_report->>'app', 20), left(p_report->>'os', 40), left(p_report->>'mc', 40), left(p_report->>'loader', 20));
end;
$$;

revoke all on function public.report_crash(jsonb) from public;
grant execute on function public.report_crash(jsonb) to anon, authenticated;

create or replace view public.crash_summary with (security_invoker = true) as
  select title, kind, count(*) as adet, max(app) as son_surum, max(created_at) as son_gorulme,
         array_agg(distinct mc) filter (where mc is not null) as minecraft
  from public.crash_reports
  where created_at > now() - interval '30 days'
  group by title, kind
  order by count(*) desc;
revoke all on public.crash_summary from anon, authenticated;
