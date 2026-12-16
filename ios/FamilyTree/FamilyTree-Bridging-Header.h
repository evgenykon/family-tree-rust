#ifndef FamilyTree_Bridging_Header_h
#define FamilyTree_Bridging_Header_h

/// Загружает .at5 и возвращает JSON {"ok":true,"data":{...}} | {"ok":false,"error":"..."}.
/// Возвращённую строку нужно освободить через ft_free.
char *ft_load(const char *path);
void ft_free(char *ptr);
const char *ft_version(void);

#endif
